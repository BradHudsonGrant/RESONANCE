//! The binary frames that carry the Mix view's real-time data on the socket: meters, playheads,
//! the audio thread's counts and each deck's waveform. Commands stay JSON text frames, and none
//! of this goes through JSON.
//!
//! Numbers are little-endian. The page reads these frames in `ui/src/lib/mix/frames.ts`, which
//! has to match the offsets here.
//!
//! A telemetry frame is 368 bytes:
//!
//! | Offset | Type | Field |
//! | --- | --- | --- |
//! | 0 | u8 | kind, 1 |
//! | 4 | u32 | device sample rate |
//! | 8 | u32 | buffer frames asked for |
//! | 12 | u32 | device period in frames |
//! | 16 | u32 | device buffer in frames |
//! | 20 | u32 | fewest frames a callback was asked for since the last frame |
//! | 24 | u32 | most frames a callback was asked for since the last frame |
//! | 28 | u32 | longest callback since the last frame, in nanoseconds |
//! | 32 | u32 | callbacks |
//! | 36 | u32 | underruns |
//! | 40 | u32 | frames missed in underruns |
//! | 44 | u32 | late callbacks |
//! | 48 | u32 | starved callbacks |
//! | 52 | u32 | stream errors |
//! | 56 | u32 | frames left out of a recording |
//! | 64 | 120 bytes | deck A |
//! | 184 | 120 bytes | deck B |
//! | 304 | 24 bytes | preview channel |
//! | 328 | 40 bytes | mixer |
//!
//! Counts are totals since the device opened, wrapping at 2^32. Each deck is:
//!
//! | Offset | Type | Field |
//! | --- | --- | --- |
//! | 0 | f64 | position being heard, in seconds |
//! | 8 | f64 | duration in seconds |
//! | 16 | f32 | left meter, 0 to 1 |
//! | 20 | f32 | right meter, 0 to 1 |
//! | 24 | u32 | generation, 0 for an empty deck |
//! | 28 | u8 | 1 playing, 2 keylock, 4 sync, 8 in the headphones |
//! | 32 | f64 | seconds of track played a second, 0 while stopped |
//! | 40 | f64 | the deck's speed against the track's own tempo |
//! | 48 | f64 | beats from the start of the grid, NaN without one |
//! | 56 | f64 | the cue point, in seconds |
//! | 64 | f64 | start of the running loop, NaN without one |
//! | 72 | f64 | end of the running loop, NaN without one |
//! | 80 | f32 | trim in dB |
//! | 84 | 3 f32 | EQ knobs, low, mid and high, 0 to 1 |
//! | 96 | f32 | filter knob, -1 to 1 |
//! | 100 | f32 | fader, 0 to 1 |
//! | 104 | f32 | echo send, 0 to 1 |
//! | 108 | f32 | echo length in beats |
//! | 112 | f32 | gain from the fader and crossfader to the master |
//! | 116 | f32 | how much of the track is decoded, 0 to 1 |
//!
//! The mixer is:
//!
//! | Offset | Type | Field |
//! | --- | --- | --- |
//! | 0 | f32 | master left meter, 0 to 1 |
//! | 4 | f32 | master right meter, 0 to 1 |
//! | 8 | f32 | how far the limiter turned the master down, in dB |
//! | 12 | f32 | seconds recorded, NaN when not recording |
//! | 16 | f32 | crossfader, -1 to 1 |
//! | 20 | f32 | master level in dB |
//! | 24 | f32 | headphone level in dB |
//! | 28 | f32 | headphone blend, 0 to 1 |
//! | 32 | u8 | 1 crossfader cut, 2 split headphones, 4 quantise |
//!
//! The preview channel is 24 bytes:
//!
//! | Offset | Type | Field |
//! | --- | --- | --- |
//! | 0 | f64 | position being heard, in seconds |
//! | 8 | f64 | duration, in seconds |
//! | 16 | u32 | generation, 0 when unloaded |
//! | 20 | u8 | 1 while playing |
//!
//! A waveform frame is a 16-byte header and then four bytes for each bin: its peak and the RMS levels
//! of its low, mid and high bands, each with 255 at full scale.
//!
//! | Offset | Type | Field |
//! | --- | --- | --- |
//! | 0 | u8 | kind, 2 |
//! | 1 | u8 | deck, 0 for A and 1 for B |
//! | 4 | u32 | generation |
//! | 8 | u32 | bins per second |
//! | 12 | u32 | bins |

use resonance_core::deck::{ChannelState, MixerState};
use resonance_core::mixer::CrossfaderCurve;
use resonance_core::waveform::{BIN_BYTES, BINS_PER_SECOND, Waveform};
use resonance_engine::{DeckId, DeckTelemetry, MasterTelemetry, PreviewTelemetry, Telemetry};

pub const TELEMETRY: u8 = 1;
pub const WAVEFORM: u8 = 2;
pub const TELEMETRY_LENGTH: usize = 368;
const DECKS_AT: usize = 64;
const DECK_LENGTH: usize = 120;
const PREVIEW_AT: usize = 304;
const MIXER_AT: usize = 328;
const WAVEFORM_HEADER_LENGTH: usize = 16;

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn new(kind: u8, length: usize) -> Self {
        let mut bytes = Vec::with_capacity(length);
        bytes.extend_from_slice(&[kind, 0, 0, 0]);
        Self { bytes }
    }

    fn u8(&mut self, value: u8) -> &mut Self {
        self.bytes.push(value);
        self
    }

    fn u32(&mut self, value: u32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    /// Counts travel as 32 bits so the page reads them as plain numbers.
    fn count(&mut self, value: u64) -> &mut Self {
        self.u32(value as u32)
    }

    fn f32(&mut self, value: f32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    fn f64(&mut self, value: f64) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    /// A knob's position or a level, which the page needs no more than 32 bits of.
    fn level(&mut self, value: f64) -> &mut Self {
        self.f32(value as f32)
    }

    fn flags(&mut self, flags: &[bool]) -> &mut Self {
        self.u8(flags
            .iter()
            .enumerate()
            .map(|(bit, on)| u8::from(*on) << bit)
            .sum())
    }

    fn pad_to(&mut self, length: usize) -> &mut Self {
        self.bytes.resize(length, 0);
        self
    }
}

pub fn telemetry(telemetry: &Telemetry, mixer: &MixerState) -> Vec<u8> {
    let engine = &telemetry.engine;
    let mut frame = Writer::new(TELEMETRY, TELEMETRY_LENGTH);
    frame
        .u32(engine.sample_rate)
        .u32(engine.requested_buffer_frames)
        .u32(engine.period_frames)
        .u32(engine.buffer_frames)
        .u32(engine.window_min_frames)
        .u32(engine.window_max_frames)
        .u32(u32::try_from(engine.window_max_callback_ns).unwrap_or(u32::MAX))
        .count(engine.callbacks)
        .count(engine.underruns)
        .count(engine.missing_frames)
        .count(engine.late_callbacks)
        .count(engine.starved_callbacks)
        .count(engine.stream_errors)
        .count(engine.unrecorded_frames);
    for (index, deck) in telemetry.decks.iter().enumerate() {
        frame.pad_to(DECKS_AT + index * DECK_LENGTH);
        write_deck(&mut frame, deck, &mixer.channels[index]);
    }
    frame.pad_to(PREVIEW_AT);
    write_preview(&mut frame, &telemetry.preview);
    frame.pad_to(MIXER_AT);
    write_mixer(&mut frame, &telemetry.master, mixer);
    frame.pad_to(TELEMETRY_LENGTH);
    frame.bytes
}

fn write_preview(frame: &mut Writer, preview: &PreviewTelemetry) {
    frame
        .f64(preview.position_seconds)
        .f64(preview.duration_seconds)
        .u32(preview.generation)
        .u8(u8::from(preview.playing));
}

fn write_deck(frame: &mut Writer, deck: &DeckTelemetry, channel: &ChannelState) {
    let [loop_start, loop_end] = deck.looping.unwrap_or([f64::NAN; 2]);
    let start = frame.bytes.len();
    frame
        .f64(deck.position_seconds)
        .f64(deck.duration_seconds)
        .f32(deck.meter[0])
        .f32(deck.meter[1])
        .u32(deck.generation)
        .flags(&[deck.playing, deck.keylock, deck.sync, channel.phones])
        .pad_to(start + 32)
        .f64(deck.rate)
        .f64(deck.tempo)
        .f64(deck.beat.unwrap_or(f64::NAN))
        .f64(deck.cue_seconds)
        .f64(loop_start)
        .f64(loop_end)
        .level(channel.trim_db)
        .level(channel.eq[0])
        .level(channel.eq[1])
        .level(channel.eq[2])
        .level(channel.filter)
        .level(channel.fader)
        .level(channel.echo)
        .level(channel.echo_beats)
        .f32(deck.to_master)
        .f32(deck.decoded);
}

fn write_mixer(frame: &mut Writer, master: &MasterTelemetry, mixer: &MixerState) {
    frame
        .f32(master.meter[0])
        .f32(master.meter[1])
        .f32(master.limited_db)
        .level(master.recorded_seconds.unwrap_or(f64::NAN))
        .level(mixer.crossfader)
        .level(mixer.master_db)
        .level(mixer.phones_db)
        .level(mixer.phones_blend)
        .flags(&[
            mixer.curve == CrossfaderCurve::Cut,
            mixer.phones_split,
            mixer.quantise,
        ]);
}

pub fn waveform(deck: DeckId, generation: u32, waveform: &Waveform) -> Vec<u8> {
    let bins = waveform.bins.len();
    let mut frame = Writer::new(WAVEFORM, WAVEFORM_HEADER_LENGTH + BIN_BYTES * bins);
    frame.bytes[1] = deck.index() as u8;
    frame
        .u32(generation)
        .u32(BINS_PER_SECOND)
        .u32(u32::try_from(bins).unwrap_or(u32::MAX));
    for bin in &waveform.bins {
        frame.bytes.extend_from_slice(&bin.to_bytes());
    }
    frame.bytes
}

#[cfg(test)]
mod tests {
    use resonance_core::waveform::Bin;
    use resonance_engine::EngineTelemetry;

    use super::*;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn f32_at(bytes: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn f64_at(bytes: &[u8], at: usize) -> f64 {
        f64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
    }

    #[test]
    fn a_telemetry_frame_puts_every_field_at_its_documented_offset() {
        let reading = Telemetry {
            decks: [
                DeckTelemetry {
                    generation: 3,
                    playing: true,
                    sync: true,
                    position_seconds: 61.25,
                    duration_seconds: 300.5,
                    rate: 1.03,
                    tempo: 1.02,
                    beat: Some(128.5),
                    cue_seconds: 15.0,
                    looping: Some([60.0, 62.0]),
                    meter: [0.75, 0.5],
                    to_master: 0.25,
                    decoded: 1.0,
                    ..DeckTelemetry::default()
                },
                DeckTelemetry {
                    generation: 4,
                    duration_seconds: 200.0,
                    meter: [0.0, 0.25],
                    ..DeckTelemetry::default()
                },
            ],
            master: MasterTelemetry {
                meter: [0.9, 0.8],
                limited_db: 1.5,
                recorded_seconds: Some(12.0),
            },
            preview: PreviewTelemetry {
                generation: 9,
                playing: true,
                position_seconds: 12.5,
                duration_seconds: 245.0,
            },
            engine: EngineTelemetry {
                sample_rate: 48_000,
                requested_buffer_frames: 256,
                period_frames: 480,
                buffer_frames: 1056,
                callbacks: 1000,
                underruns: 2,
                missing_frames: 300,
                late_callbacks: 5,
                starved_callbacks: 1,
                stream_errors: 0,
                unrecorded_frames: 6,
                window_min_frames: 470,
                window_max_frames: 490,
                window_max_callback_ns: 51_000,
            },
        };
        let mut mixer = MixerState::default();
        mixer.channels[0].eq = [0.0, 0.25, 0.75];
        mixer.channels[0].phones = true;
        mixer.channels[1].fader = 0.5;
        mixer.crossfader = -0.5;

        let frame = telemetry(&reading, &mixer);

        assert_eq!(frame.len(), TELEMETRY_LENGTH);
        assert_eq!(frame[0], TELEMETRY);
        let header: Vec<u32> = (1..15).map(|field| u32_at(&frame, field * 4)).collect();
        assert_eq!(
            header,
            [
                48_000, 256, 480, 1056, 470, 490, 51_000, 1000, 2, 300, 5, 1, 0, 6
            ]
        );
        for (at, value) in [
            (0, 61.25),
            (8, 300.5),
            (32, 1.03),
            (40, 1.02),
            (48, 128.5),
            (56, 15.0),
            (64, 60.0),
            (72, 62.0),
            (128, 200.0),
        ] {
            assert_eq!(f64_at(&frame, DECKS_AT + at), value, "at {at}");
        }
        for (at, value) in [
            (16, 0.75),
            (20, 0.5),
            (84, 0.0),
            (88, 0.25),
            (92, 0.75),
            (100, 1.0),
            (112, 0.25),
            (116, 1.0),
            (220, 0.5),
        ] {
            assert_eq!(f32_at(&frame, DECKS_AT + at), value, "at {at}");
        }
        assert_eq!(u32_at(&frame, DECKS_AT + 24), 3);
        assert_eq!(frame[DECKS_AT + 28], 0b1101);
        assert_eq!(frame[DECKS_AT + DECK_LENGTH + 28], 0);
        assert!(f64_at(&frame, DECKS_AT + DECK_LENGTH + 48).is_nan());
        assert_eq!(f64_at(&frame, PREVIEW_AT), 12.5);
        assert_eq!(f64_at(&frame, PREVIEW_AT + 8), 245.0);
        assert_eq!(u32_at(&frame, PREVIEW_AT + 16), 9);
        assert_eq!(frame[PREVIEW_AT + 20], 1);
        let mixed: Vec<f32> = (0..5).map(|n| f32_at(&frame, MIXER_AT + 4 * n)).collect();
        assert_eq!(mixed, [0.9, 0.8, 1.5, 12.0, -0.5]);
        assert_eq!(frame[MIXER_AT + 32], 0b100);
    }

    #[test]
    fn a_waveform_frame_carries_its_deck_generation_and_bins_in_order() {
        let waveform = Waveform {
            bins: vec![
                Bin {
                    peak: 10,
                    low: 5,
                    mid: 4,
                    high: 3,
                },
                Bin {
                    peak: 255,
                    low: 90,
                    mid: 60,
                    high: 20,
                },
            ],
            frames: 300,
            sample_rate: 44_100,
        };

        let frame = super::waveform(DeckId::B, 7, &waveform);

        assert_eq!(frame[..2], [WAVEFORM, 1]);
        assert_eq!(u32_at(&frame, 4), 7);
        assert_eq!(u32_at(&frame, 8), BINS_PER_SECOND);
        assert_eq!(u32_at(&frame, 12), 2);
        assert_eq!(frame[16..], [10, 5, 4, 3, 255, 90, 60, 20]);
    }
}

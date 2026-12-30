//! What the audio callback tells the rest of the program. Everything here is an atomic, so the
//! callback writes without waiting and readers never hold it up.

use std::hint;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};

use crate::DECKS;

/// The audio clock as of the last callback, published as a sequence lock so a reader sees the
/// fields of one callback together. The callback is the only writer and never waits; a reader
/// that lands on a write in progress reads again.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    sequence: AtomicU64,
    anchor_ns: AtomicU64,
    latency_ns: AtomicU64,
    rendered_frames: AtomicU64,
    decks: [DeckCells; DECKS],
    preview_generation: AtomicU32,
    preview_state_seq: AtomicU32,
    preview_played_frames: AtomicU64,
    preview_playing: AtomicU32,
    preview_ended: AtomicU32,
}

#[derive(Debug, Default)]
struct DeckCells {
    state_seq: AtomicU32,
    flags: AtomicU32,
    /// The numbers of a [`DeckReading`], as the bits of an `f64`, in the order `numbers` gives.
    numbers: [AtomicU64; 7],
}

/// A deck as the callback left it before filling its buffer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct DeckReading {
    pub state_seq: u32,
    pub playing: bool,
    pub keylock: bool,
    pub sync: bool,
    pub position_seconds: f64,
    /// Seconds of track played per second, zero while stopped.
    pub rate: f64,
    /// The rate the deck plays or would play at.
    pub tempo: f64,
    /// Beats from the start of the grid, when the track has one.
    pub beat: Option<f64>,
    pub cue_seconds: f64,
    /// Where the loop starts and ends, in seconds, while the deck is looping.
    pub looping: Option<[f64; 2]>,
}

const PLAYING: u32 = 1;
const KEYLOCK: u32 = 2;
const SYNC: u32 = 4;
const HAS_BEAT: u32 = 8;
const LOOPING: u32 = 16;

impl DeckCells {
    fn store(&self, reading: &DeckReading) {
        let flag = |on: bool, bit: u32| if on { bit } else { 0 };
        self.state_seq.store(reading.state_seq, Ordering::Relaxed);
        self.flags.store(
            flag(reading.playing, PLAYING)
                | flag(reading.keylock, KEYLOCK)
                | flag(reading.sync, SYNC)
                | flag(reading.beat.is_some(), HAS_BEAT)
                | flag(reading.looping.is_some(), LOOPING),
            Ordering::Relaxed,
        );
        let [start, end] = reading.looping.unwrap_or_default();
        let numbers = [
            reading.position_seconds,
            reading.rate,
            reading.tempo,
            reading.beat.unwrap_or_default(),
            reading.cue_seconds,
            start,
            end,
        ];
        for (cell, number) in self.numbers.iter().zip(numbers) {
            cell.store(number.to_bits(), Ordering::Relaxed);
        }
    }

    fn load(&self) -> DeckReading {
        let flags = self.flags.load(Ordering::Relaxed);
        let number = |index: usize| f64::from_bits(self.numbers[index].load(Ordering::Relaxed));
        DeckReading {
            state_seq: self.state_seq.load(Ordering::Relaxed),
            playing: flags & PLAYING != 0,
            keylock: flags & KEYLOCK != 0,
            sync: flags & SYNC != 0,
            position_seconds: number(0),
            rate: number(1),
            tempo: number(2),
            beat: (flags & HAS_BEAT != 0).then(|| number(3)),
            cue_seconds: number(4),
            looping: (flags & LOOPING != 0).then(|| [number(5), number(6)]),
        }
    }
}

/// One callback's view of the clock.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ClockReading {
    /// When the callback began, in nanoseconds from the engine's start.
    pub anchor_ns: u64,
    /// How long after `anchor_ns` the first frame of that callback's buffer is heard.
    pub latency_ns: u64,
    /// Frames sent to the device before that buffer.
    pub rendered_frames: u64,
    pub decks: [DeckReading; DECKS],
    pub preview_generation: u32,
    pub preview_state_seq: u32,
    pub preview_played_frames: u64,
    pub preview_playing: bool,
    pub preview_ended: bool,
}

impl Clock {
    pub fn publish(&self, reading: &ClockReading) {
        let sequence = self.sequence.load(Ordering::Relaxed);
        self.sequence
            .store(sequence.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        self.anchor_ns.store(reading.anchor_ns, Ordering::Relaxed);
        self.latency_ns.store(reading.latency_ns, Ordering::Relaxed);
        self.rendered_frames
            .store(reading.rendered_frames, Ordering::Relaxed);
        for (cells, deck) in self.decks.iter().zip(&reading.decks) {
            cells.store(deck);
        }
        self.preview_generation
            .store(reading.preview_generation, Ordering::Relaxed);
        self.preview_state_seq
            .store(reading.preview_state_seq, Ordering::Relaxed);
        self.preview_played_frames
            .store(reading.preview_played_frames, Ordering::Relaxed);
        self.preview_playing
            .store(u32::from(reading.preview_playing), Ordering::Relaxed);
        self.preview_ended
            .store(u32::from(reading.preview_ended), Ordering::Relaxed);
        self.sequence
            .store(sequence.wrapping_add(2), Ordering::Release);
    }

    pub fn read(&self) -> ClockReading {
        loop {
            let before = self.sequence.load(Ordering::Acquire);
            if before % 2 == 1 {
                hint::spin_loop();
                continue;
            }
            let reading = ClockReading {
                anchor_ns: self.anchor_ns.load(Ordering::Relaxed),
                latency_ns: self.latency_ns.load(Ordering::Relaxed),
                rendered_frames: self.rendered_frames.load(Ordering::Relaxed),
                decks: std::array::from_fn(|deck| self.decks[deck].load()),
                preview_generation: self.preview_generation.load(Ordering::Relaxed),
                preview_state_seq: self.preview_state_seq.load(Ordering::Relaxed),
                preview_played_frames: self.preview_played_frames.load(Ordering::Relaxed),
                preview_playing: self.preview_playing.load(Ordering::Relaxed) != 0,
                preview_ended: self.preview_ended.load(Ordering::Relaxed) != 0,
            };
            fence(Ordering::Acquire);
            if self.sequence.load(Ordering::Relaxed) == before {
                return reading;
            }
        }
    }
}

/// Counts kept by the callback. Totals only grow; the `window_` values are taken and reset by
/// the one reader that samples them for the page.
#[derive(Debug)]
pub(crate) struct Counters {
    pub callbacks: AtomicU64,
    /// Blocks in which a playing deck reached a part of its track that was not decoded yet.
    pub underruns: AtomicU64,
    /// Frames of silence those underruns put in place of music.
    pub missing_frames: AtomicU64,
    /// Callbacks that asked for more than one and a half device periods, so the thread ran late.
    pub late_callbacks: AtomicU64,
    /// Callbacks that found the device's buffer empty, which is heard as a dropout.
    pub starved_callbacks: AtomicU64,
    pub stream_errors: AtomicU64,
    /// Frames left out of a recording because the disk fell behind.
    pub unrecorded_frames: AtomicU64,
    /// The device period in frames, known once the stream is open.
    pub period_frames: AtomicU32,
    /// The device's whole buffer in frames, which the first callback is asked to fill.
    pub buffer_frames: AtomicU32,
    pub window_min_frames: AtomicU32,
    pub window_max_frames: AtomicU32,
    pub window_max_cost_ns: AtomicU64,
}

impl Default for Counters {
    fn default() -> Self {
        Self {
            callbacks: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            missing_frames: AtomicU64::new(0),
            late_callbacks: AtomicU64::new(0),
            starved_callbacks: AtomicU64::new(0),
            stream_errors: AtomicU64::new(0),
            unrecorded_frames: AtomicU64::new(0),
            period_frames: AtomicU32::new(0),
            buffer_frames: AtomicU32::new(0),
            window_min_frames: AtomicU32::new(u32::MAX),
            window_max_frames: AtomicU32::new(0),
            window_max_cost_ns: AtomicU64::new(0),
        }
    }
}

/// The loudest sample each deck, and then the master, played since the last reading, per channel.
/// Decks are read after their EQ and before their fader. Amplitudes are never negative, and non-negative floats order the same way as their bits, so `fetch_max` on the bits
/// keeps the largest.
#[derive(Debug, Default)]
pub(crate) struct Peaks {
    bits: [[AtomicU32; 2]; DECKS + 1],
}

impl Peaks {
    pub fn raise(&self, deck: usize, channel: usize, amplitude: f32) {
        self.bits[deck][channel].fetch_max(amplitude.to_bits(), Ordering::Relaxed);
    }

    pub fn take(&self, deck: usize, channel: usize) -> f32 {
        f32::from_bits(self.bits[deck][channel].swap(0, Ordering::Relaxed))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Published {
    pub clock: Clock,
    pub counters: Counters,
    pub peaks: Peaks,
    /// The least the limiter has let through since the last reading, as one minus its gain in
    /// the bits of an `f32`, so that zero is untouched.
    limited: AtomicU32,
}

impl Published {
    pub fn report(&self, limiter_gain: f32) {
        self.limited
            .fetch_max((1.0 - limiter_gain).max(0.0).to_bits(), Ordering::Relaxed);
    }

    /// The limiter's lowest gain since the last call.
    pub fn take_limiter_gain(&self) -> f32 {
        1.0 - f32::from_bits(self.limited.swap(0, Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_gives_back_what_was_published() {
        let clock = Clock::default();
        let reading = ClockReading {
            anchor_ns: 5_000_000,
            latency_ns: 21_000_000,
            decks: [
                DeckReading {
                    playing: true,
                    sync: true,
                    position_seconds: 61.5,
                    rate: 1.02,
                    beat: Some(128.25),
                    looping: Some([60.0, 62.0]),
                    ..DeckReading::default()
                },
                DeckReading::default(),
            ],
            ..ClockReading::default()
        };

        clock.publish(&reading);

        assert_eq!(clock.read(), reading);
    }

    #[test]
    fn peaks_keep_the_largest_since_the_last_reading_and_reset_when_read() {
        let peaks = Peaks::default();

        peaks.raise(1, 0, 0.25);
        peaks.raise(1, 0, 0.75);
        peaks.raise(1, 0, 0.5);

        assert_eq!(peaks.take(1, 0), 0.75);
        assert_eq!(peaks.take(1, 0), 0.0);
        assert_eq!(peaks.take(0, 0), 0.0);
    }
}

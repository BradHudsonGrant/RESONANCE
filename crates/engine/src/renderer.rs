//! What the audio callback plays: two deck channels through the mixer, the preview channel, the
//! headphones and the recording.
//!
//! It never allocates, locks, logs or does I/O. Commands arrive through a ring buffer, tracks are
//! read from memory the decoder fills, what it reports goes out through atomics in [`Published`],
//! and anything that has to be freed is sent back to be freed elsewhere.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use cpal::OutputCallbackInfo;
use resonance_core::beat_map::BeatMap;
use resonance_core::mixer::{CrossfaderCurve, crossfader_gains};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::DECKS;
use crate::dsp::{Echo, Frame, Isolator, Limiter, Smoothed, SweepFilter};
use crate::metronome::{Metronome, MetronomeBeats};
use crate::playhead::{BLOCK, Kernel, Lead, Move, Playhead};
use crate::preview::PreviewFeed;
use crate::published::{ClockReading, DeckReading, Published};
use crate::track_audio::TrackAudio;

/// One-pole gain smoother time constant (~5 ms settling time) so play, pause, seek and volume
/// changes on the preview never click.
const GAIN_RAMP_TAU_SECONDS: f32 = 0.005 / 3.0;

/// Room for commands on their way to the callback. The retirement queue has more than double, so
/// what one callback replaces always fits.
const CONTROL_CAPACITY: usize = 256;

/// The most frames mixed in one pass. A longer callback is done in several.
const MOST_FRAMES: usize = 4_096;

/// Something the callback has finished with, on its way to be freed. Nothing reads the fields:
/// dropping them is the point.
#[allow(dead_code)]
pub(crate) enum Retired {
    Track(Option<Arc<TrackAudio>>, Option<Arc<BeatMap>>),
    Preview(PreviewFeed),
    Metronome(MetronomeBeats),
    Samples(Producer<f32>),
}

/// A mixer control on one deck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Knob {
    Trim,
    Eq(usize),
    Filter,
    Fader,
    Echo,
    /// The echo's length in beats.
    EchoBeats,
    /// Heard in the headphones before the fader.
    Phones,
}

pub(crate) enum Control {
    Load {
        deck: usize,
        audio: Arc<TrackAudio>,
        grid: Option<Arc<BeatMap>>,
        cue: f64,
        state_seq: u32,
    },
    Grid {
        deck: usize,
        grid: Option<Arc<BeatMap>>,
    },
    Move {
        deck: usize,
        action: Move,
        state_seq: u32,
    },
    Knob {
        deck: usize,
        knob: Knob,
        value: f32,
    },
    Crossfader {
        position: f32,
        curve: CrossfaderCurve,
    },
    Master {
        gain: f32,
    },
    Phones {
        gain: f32,
        /// 0 for the cued decks alone, 1 for the master alone.
        blend: f32,
        /// Headphones on the left side and the master on the right, for a stereo-only device.
        split: bool,
    },
    /// The decks after their EQ, as mono pairs, for the live measurements.
    Tap(Option<Producer<f32>>),
    /// The master, as heard.
    Record(Option<Producer<f32>>),
    PreviewLoad {
        feed: PreviewFeed,
        play: bool,
    },
    PreviewPlay {
        playing: bool,
        state_seq: u32,
    },
    PreviewSetGain {
        gain: f32,
    },
    /// Beats to click on in the preview channel, or none to stop.
    PreviewMetronome {
        beats: Option<MetronomeBeats>,
    },
}

/// One side of the mixer, from the record to the crossfader.
struct Channel {
    playhead: Playhead,
    state_seq: u32,
    trim: Smoothed,
    isolator: Isolator,
    filter: SweepFilter,
    echo: Echo,
    echo_beats: f64,
    fader: Smoothed,
    crossfade: Smoothed,
    phones: Smoothed,
}

impl Channel {
    fn new(sample_rate: u32) -> Self {
        Self {
            playhead: Playhead::new(sample_rate),
            state_seq: 0,
            trim: Smoothed::new(1.0, sample_rate),
            isolator: Isolator::new(sample_rate),
            filter: SweepFilter::new(sample_rate),
            echo: Echo::new(sample_rate),
            echo_beats: 0.75,
            fader: Smoothed::new(1.0, sample_rate),
            crossfade: Smoothed::new(1.0, sample_rate),
            phones: Smoothed::new(0.0, sample_rate),
        }
    }

    fn turn(&mut self, knob: Knob, value: f32) {
        match knob {
            Knob::Trim => self.trim.set(value),
            Knob::Eq(band) => self.isolator.set_gain(band, value),
            Knob::Filter => self.filter.set(value),
            Knob::Fader => self.fader.set(value),
            Knob::Echo => self.echo.set_send(value),
            Knob::EchoBeats => self.echo_beats = f64::from(value),
            Knob::Phones => self.phones.set(value),
        }
    }

    fn reading(&self) -> DeckReading {
        let head = &self.playhead;
        let bounds = head
            .looping
            .map(|active| [active.start, active.end].map(|frames| head.to_seconds(frames)));
        DeckReading {
            state_seq: self.state_seq,
            playing: head.playing,
            keylock: head.keylock,
            sync: head.sync,
            position_seconds: head.seconds(),
            rate: if head.playing { head.rate() } else { 0.0 },
            tempo: head.rate(),
            beat: head.beat(),
            cue_seconds: head.cue_seconds(),
            looping: bounds,
        }
    }
}

#[derive(Default)]
struct PreviewChannel {
    feed: Option<PreviewFeed>,
    fading_feed: Option<PreviewFeed>,
    playing: bool,
    ended: bool,
    played_frames: u64,
    generation: u32,
    state_seq: u32,
    target_gain: f32,
    current_gain: f32,
    fade_out_gain: f32,
}

pub(crate) struct Renderer {
    controls: Consumer<Control>,
    retired: Producer<Retired>,
    kernel: Kernel,
    decks: [Channel; DECKS],
    master: Smoothed,
    limiter: Limiter,
    phones_gain: Smoothed,
    phones_blend: Smoothed,
    split: bool,
    /// Whether anything is being listened to in the headphones.
    phones_open: bool,
    tap: Option<Producer<f32>>,
    recording: Option<Producer<f32>>,
    preview: PreviewChannel,
    preview_bus: Box<[f32]>,
    metronome: Metronome,
    pub published: Arc<Published>,
    channels: usize,
    gain_alpha: f32,
    epoch: Instant,
    rendered_frames: u64,
    first_callback: bool,
    /// Set for an exclusive stream, which is always asked for exactly one period. Lateness then
    /// shows in the time between callbacks rather than in how much each is asked for.
    pub event_period: Option<Duration>,
    last_entered: Option<Instant>,
}

impl Renderer {
    pub fn new(
        published: &Arc<Published>,
        epoch: Instant,
    ) -> (Self, Producer<Control>, Consumer<Retired>) {
        let (controls, controls_in_callback) = RingBuffer::new(CONTROL_CAPACITY);
        let (retired_in_callback, retired) = RingBuffer::new(CONTROL_CAPACITY * 3);
        const RATE: u32 = 48_000;
        let mut renderer = Self {
            controls: controls_in_callback,
            retired: retired_in_callback,
            kernel: Kernel::new(),
            decks: std::array::from_fn(|_| Channel::new(RATE)),
            master: Smoothed::new(1.0, RATE),
            limiter: Limiter::new(RATE),
            phones_gain: Smoothed::new(1.0, RATE),
            phones_blend: Smoothed::new(0.0, RATE),
            split: false,
            phones_open: false,
            tap: None,
            recording: None,
            preview: PreviewChannel {
                target_gain: 1.0,
                ..PreviewChannel::default()
            },
            preview_bus: vec![0.0; MOST_FRAMES * 2].into_boxed_slice(),
            metronome: Metronome::new(RATE),
            published: Arc::clone(published),
            channels: 2,
            gain_alpha: 0.0,
            epoch,
            rendered_frames: 0,
            first_callback: true,
            event_period: None,
            last_entered: None,
        };
        renderer.set_format(RATE, 2);
        (renderer, controls, retired)
    }

    /// Called once, before the first callback: the echo lines are sized to the rate here.
    pub fn set_format(&mut self, sample_rate: u32, channels: usize) {
        let rate = sample_rate.max(1);
        self.channels = channels.max(1);
        self.decks = std::array::from_fn(|_| Channel::new(rate));
        self.master = Smoothed::new(1.0, rate);
        self.phones_gain = Smoothed::new(1.0, rate);
        self.phones_blend = Smoothed::new(0.0, rate);
        self.limiter = Limiter::new(rate);
        self.metronome.set_rate(sample_rate);
        let tau_samples = GAIN_RAMP_TAU_SECONDS * (rate as f32);
        self.gain_alpha = 1.0 - (-1.0 / tau_samples).exp();
    }

    pub fn render(&mut self, out: &mut [f32], info: &OutputCallbackInfo) {
        let stamp = info.timestamp();
        let latency = stamp.playback.saturating_duration_since(stamp.callback);
        self.render_with_latency(out, latency);
    }

    pub fn render_with_latency(&mut self, out: &mut [f32], latency: Duration) {
        let entered = Instant::now();
        while let Ok(control) = self.controls.pop() {
            self.apply(control);
        }
        let frames = out.len() / self.channels;
        let reading = ClockReading {
            anchor_ns: nanos(entered.saturating_duration_since(self.epoch)),
            latency_ns: nanos(latency),
            rendered_frames: self.rendered_frames,
            decks: std::array::from_fn(|deck| self.decks[deck].reading()),
            preview_generation: self.preview.generation,
            preview_state_seq: self.preview.state_seq,
            preview_played_frames: self.preview.played_frames,
            preview_playing: self.preview.playing,
            preview_ended: self.preview.ended,
        };
        let channels = self.channels;
        for part in out.chunks_mut(MOST_FRAMES * channels) {
            self.render_part(part);
        }
        self.published.clock.publish(&reading);
        self.rendered_frames += frames as u64;
        self.published.report(self.limiter.deepest);
        self.limiter.deepest = 1.0;
        self.count(u32::try_from(frames).unwrap_or(u32::MAX), entered);
    }

    fn render_part(&mut self, out: &mut [f32]) {
        let frames = out.len() / self.channels;
        let bus = &mut self.preview_bus[..frames * 2];
        bus.fill(0.0);
        let heard = self
            .preview
            .render(bus, 2, frames, &mut self.retired, self.gain_alpha);
        if let Some((from_frame, played)) = heard {
            self.metronome
                .render(bus, 2, from_frame, played, self.preview.target_gain);
        }
        let mut done = 0;
        while done < frames {
            let count = BLOCK.min(frames - done);
            let samples = &mut out[done * self.channels..(done + count) * self.channels];
            self.render_block(samples, done, count);
            done += count;
        }
    }

    fn render_block(&mut self, out: &mut [f32], bus_at: usize, count: usize) {
        let leads: [Option<Lead>; DECKS] = std::array::from_fn(|deck| self.lead_for(deck));
        let mut sounds = [[[0.0f32; 2]; BLOCK]; DECKS];
        for (index, channel) in self.decks.iter_mut().enumerate() {
            let heard =
                channel
                    .playhead
                    .render(&self.kernel, &mut sounds[index][..count], leads[index]);
            if heard < count {
                let counters = &self.published.counters;
                counters.underruns.fetch_add(1, Ordering::Relaxed);
                counters
                    .missing_frames
                    .fetch_add((count - heard) as u64, Ordering::Relaxed);
            }
            if let Some(beat) = channel.playhead.beat_length() {
                channel.echo.set_delay_frames(beat * channel.echo_beats);
            }
        }
        let mut peaks = [[0.0f32; 2]; DECKS];
        let mut master_peak = [0.0f32; 2];
        let preview_in_phones = self.phones_open && (self.split || self.channels >= 4);
        for frame in 0..count {
            let mut master = [0.0f32; 2];
            let mut cued = [0.0f32; 2];
            let mut tapped = [0.0f32; DECKS];
            for (index, channel) in self.decks.iter_mut().enumerate() {
                let trim = channel.trim.next();
                let input = sounds[index][frame].map(|sample| sample * trim);
                let shaped = channel.filter.run(channel.isolator.run(input));
                let echoed = channel.echo.run(shaped);
                let gain = channel.fader.next() * channel.crossfade.next();
                let phones = channel.phones.next();
                for side in 0..2 {
                    peaks[index][side] = peaks[index][side].max(shaped[side].abs());
                    master[side] += shaped[side] * gain + echoed[side];
                    cued[side] += shaped[side] * phones;
                }
                tapped[index] = 0.5 * (shaped[0] + shaped[1]);
            }
            if let Some(tap) = &mut self.tap
                && tap.slots() >= DECKS
            {
                for sample in tapped {
                    let _ = tap.push(sample);
                }
            }
            let gain = self.master.next();
            let master = self.limiter.run(master.map(|sample| sample * gain));
            if let Some(recording) = &mut self.recording {
                if recording.slots() >= 2 {
                    let _ = recording.push(master[0]);
                    let _ = recording.push(master[1]);
                } else {
                    self.published
                        .counters
                        .unrecorded_frames
                        .fetch_add(1, Ordering::Relaxed);
                }
            }
            for side in 0..2 {
                master_peak[side] = master_peak[side].max(master[side].abs());
            }
            let at = 2 * (bus_at + frame);
            let preview = [self.preview_bus[at], self.preview_bus[at + 1]];
            self.place(
                &mut out[frame * self.channels..(frame + 1) * self.channels],
                master,
                cued,
                preview,
                preview_in_phones,
            );
        }
        for (deck, peak) in peaks.iter().enumerate() {
            self.published.peaks.raise(deck, 0, peak[0]);
            self.published.peaks.raise(deck, 1, peak[1]);
        }
        self.published.peaks.raise(DECKS, 0, master_peak[0]);
        self.published.peaks.raise(DECKS, 1, master_peak[1]);
    }

    /// Sends the master, the headphones and the preview to the device's channels.
    fn place(
        &mut self,
        out: &mut [f32],
        master: Frame,
        cued: Frame,
        preview: Frame,
        preview_in_phones: bool,
    ) {
        out.fill(0.0);
        let gain = self.phones_gain.next();
        let blend = self.phones_blend.next();
        let phones: Frame = std::array::from_fn(|side| {
            let own = if preview_in_phones {
                preview[side]
            } else {
                0.0
            };
            (cued[side] * (1.0 - blend) + master[side] * blend + own) * gain
        });
        let front = if preview_in_phones {
            master
        } else {
            [master[0] + preview[0], master[1] + preview[1]]
        };
        if out.len() == 1 {
            out[0] = 0.5 * (front[0] + front[1]);
        } else if self.split && out.len() < 4 {
            out[0] = 0.5 * (phones[0] + phones[1]);
            out[1] = 0.5 * (front[0] + front[1]);
        } else {
            out[0] = front[0];
            out[1] = front[1];
            if out.len() >= 4 {
                out[2] = phones[0];
                out[3] = phones[1];
            }
        }
    }

    /// The beat `deck` should follow, if it is synced and the other deck is there to follow. With
    /// both synced, the one that has been playing longer leads.
    fn lead_for(&self, deck: usize) -> Option<Lead> {
        let own = &self.decks[deck].playhead;
        let other = &self.decks[1 - deck].playhead;
        let follows =
            own.sync && other.playing && !(other.sync && own.running_for > other.running_for);
        follows.then(|| other.lead()).flatten()
    }

    fn retire(&mut self, retired: Retired) {
        // The queue has room: see CONTROL_CAPACITY.
        let _ = self.retired.push(retired);
    }

    fn apply(&mut self, control: Control) {
        match control {
            Control::Load {
                deck,
                audio,
                grid,
                cue,
                state_seq,
            } => {
                let channel = &mut self.decks[deck];
                channel.state_seq = state_seq;
                let (audio, grid) = channel.playhead.load(audio, grid, cue);
                self.retire(Retired::Track(audio, grid));
            }
            Control::Grid { deck, grid } => {
                let old = self.decks[deck].playhead.set_grid(grid);
                self.retire(Retired::Track(None, old));
            }
            Control::Move {
                deck,
                action,
                state_seq,
            } => {
                let channel = &mut self.decks[deck];
                channel.state_seq = state_seq;
                if channel.playhead.is_loaded() {
                    channel.playhead.act(action);
                }
            }
            Control::Knob { deck, knob, value } => {
                self.decks[deck].turn(knob, value);
                self.phones_open = self.decks.iter().any(|channel| channel.phones.is_wanted());
            }
            Control::Crossfader { position, curve } => {
                let gains = crossfader_gains(f64::from(position), curve);
                for (channel, gain) in self.decks.iter_mut().zip(gains) {
                    channel.crossfade.set(gain as f32);
                }
            }
            Control::Master { gain } => self.master.set(gain),
            Control::Phones { gain, blend, split } => {
                self.phones_gain.set(gain);
                self.phones_blend.set(blend);
                self.split = split;
            }
            Control::Tap(tap) => {
                if let Some(old) = std::mem::replace(&mut self.tap, tap) {
                    self.retire(Retired::Samples(old));
                }
            }
            Control::Record(recording) => {
                if let Some(old) = std::mem::replace(&mut self.recording, recording) {
                    self.retire(Retired::Samples(old));
                }
            }
            Control::PreviewLoad { feed, play } => {
                if let Some(old) = self.preview.feed.take() {
                    if self.preview.playing && self.preview.current_gain > 0.0 {
                        if let Some(stale) = self.preview.fading_feed.take() {
                            let _ = self.retired.push(Retired::Preview(stale));
                        }
                        self.preview.fade_out_gain = self.preview.current_gain;
                        self.preview.fading_feed = Some(old);
                    } else {
                        let _ = self.retired.push(Retired::Preview(old));
                    }
                }
                self.preview.played_frames = feed.start_frame;
                self.preview.generation = feed.generation;
                self.preview.state_seq = feed.state_seq;
                self.preview.feed = Some(feed);
                self.preview.playing = play;
                self.preview.ended = false;
                self.preview.current_gain = 0.0;
            }
            Control::PreviewPlay { playing, state_seq } => {
                self.preview.state_seq = state_seq;
                self.preview.playing =
                    playing && self.preview.feed.is_some() && !self.preview.ended;
            }
            Control::PreviewSetGain { gain } => {
                self.preview.target_gain = gain.clamp(0.0, 1.0);
            }
            Control::PreviewMetronome { beats } => {
                if let Some(old) = self.metronome.replace(beats) {
                    let _ = self.retired.push(Retired::Metronome(old));
                }
            }
        }
    }

    fn count(&mut self, frames: u32, entered: Instant) {
        let counters = &self.published.counters;
        counters.callbacks.fetch_add(1, Ordering::Relaxed);
        if self.first_callback {
            // The device's buffer starts empty, so the first callback is asked to fill all of it.
            counters.buffer_frames.store(frames, Ordering::Relaxed);
            self.first_callback = false;
        } else if let (Some(period), Some(last)) = (self.event_period, self.last_entered) {
            // An exclusive device plays one period while the next is written, so a callback
            // more than a period late has let it run dry.
            let gap = entered.saturating_duration_since(last);
            if gap > period * 2 {
                counters.starved_callbacks.fetch_add(1, Ordering::Relaxed);
            } else if gap * 2 > period * 3 {
                counters.late_callbacks.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            let buffer = counters.buffer_frames.load(Ordering::Relaxed);
            let period = counters.period_frames.load(Ordering::Relaxed);
            if buffer > 0 && frames >= buffer {
                counters.starved_callbacks.fetch_add(1, Ordering::Relaxed);
            } else if period > 0 && u64::from(frames) * 2 > u64::from(period) * 3 {
                counters.late_callbacks.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.last_entered = Some(entered);
        counters
            .window_min_frames
            .fetch_min(frames, Ordering::Relaxed);
        counters
            .window_max_frames
            .fetch_max(frames, Ordering::Relaxed);
        counters
            .window_max_cost_ns
            .fetch_max(nanos(entered.elapsed()), Ordering::Relaxed);
    }
}

fn mix_sample(out: &mut [f32], at: usize, channels: usize, gain: f32, left: f32, right: f32) {
    if channels == 1 {
        out[at] += 0.5 * gain * (left + right);
    } else {
        out[at] += gain * left;
        out[at + 1] += gain * right;
    }
}

fn mix_chunk_with_ramp(
    samples: &mut rtrb::Consumer<f32>,
    out: &mut [f32],
    channels: usize,
    frames: usize,
    gain: &mut f32,
    target_gain: f32,
    alpha: f32,
) -> usize {
    let take = samples.slots().min(frames * 2) & !1;
    if let Ok(chunk) = samples.read_chunk(take) {
        let (first, second) = chunk.as_slices();
        let pairs = first
            .as_chunks::<2>()
            .0
            .iter()
            .chain(second.as_chunks::<2>().0);
        for (frame, &[left, right]) in pairs.enumerate() {
            *gain += alpha * (target_gain - *gain);
            if (target_gain - *gain).abs() < 1e-5 {
                *gain = target_gain;
            }
            mix_sample(out, frame * channels, channels, *gain, left, right);
        }
        chunk.commit_all();
    }
    take / 2
}

impl PreviewChannel {
    fn render(
        &mut self,
        out: &mut [f32],
        channels: usize,
        frames: usize,
        retired: &mut Producer<Retired>,
        alpha: f32,
    ) -> Option<(u64, usize)> {
        if let Some(mut fading) = self.fading_feed.take() {
            let faded_frames = mix_chunk_with_ramp(
                &mut fading.samples,
                out,
                channels,
                frames,
                &mut self.fade_out_gain,
                0.0,
                alpha,
            );
            if self.fade_out_gain == 0.0
                || faded_frames < frames
                || (fading.finished.load(Ordering::Acquire) && fading.samples.is_empty())
            {
                self.fade_out_gain = 0.0;
                let _ = retired.push(Retired::Preview(fading));
            } else {
                self.fading_feed = Some(fading);
            }
        }

        let Some(feed) = self.feed.as_mut() else {
            self.playing = false;
            self.current_gain = 0.0;
            return None;
        };
        let desired_gain = if self.playing { self.target_gain } else { 0.0 };
        if !self.playing && self.current_gain == 0.0 {
            return None;
        }
        let from_frame = self.played_frames;
        let was_playing = self.playing;

        let consumed = mix_chunk_with_ramp(
            &mut feed.samples,
            out,
            channels,
            frames,
            &mut self.current_gain,
            desired_gain,
            alpha,
        );
        self.played_frames += consumed as u64;

        if !self.playing && consumed < frames {
            self.current_gain = 0.0;
        }

        if self.playing
            && consumed < frames
            && feed.finished.load(Ordering::Acquire)
            && feed.samples.is_empty()
        {
            self.playing = false;
            self.ended = true;
            self.current_gain = 0.0;
        }
        (was_playing && consumed > 0).then_some((from_frame, consumed))
    }
}

fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64};

    use cpal::{OutputStreamTimestamp, StreamInstant};

    use super::*;

    const LATENCY_NS: u64 = 20_000_000;

    fn info() -> OutputCallbackInfo {
        let callback = StreamInstant::new(1, 0);
        OutputCallbackInfo::new(OutputStreamTimestamp {
            callback,
            playback: callback + Duration::from_nanos(LATENCY_NS),
        })
    }

    fn preview_feed(frames: usize, left: f32, right: f32, finished: bool) -> PreviewFeed {
        let (mut producer, samples) = RingBuffer::new(4096);
        for _ in 0..frames {
            producer.push(left).unwrap();
            producer.push(right).unwrap();
        }
        PreviewFeed {
            samples,
            finished: Arc::new(AtomicBool::new(finished)),
            start_frame: 0,
            generation: 1,
            state_seq: 1,
        }
    }

    struct Harness {
        renderer: Renderer,
        controls: Producer<Control>,
        retired: Consumer<Retired>,
        published: Arc<Published>,
    }

    impl Harness {
        fn new() -> Self {
            let published = Arc::new(Published::default());
            let (renderer, controls, retired) = Renderer::new(&published, Instant::now());
            Self {
                renderer,
                controls,
                retired,
                published,
            }
        }

        fn send(&mut self, control: Control) {
            assert!(self.controls.push(control).is_ok());
        }

        /// Puts a track on `deck` whose every left sample is `left` and every right `right`, and
        /// starts it.
        fn playing(&mut self, deck: usize, frames: usize, left: f32, right: f32) {
            let stereo: Vec<f32> = (0..frames).flat_map(|_| [left, right]).collect();
            self.send(Control::Load {
                deck,
                audio: TrackAudio::of(&stereo, 48_000),
                grid: None,
                cue: 0.0,
                state_seq: 1,
            });
            self.send(Control::Move {
                deck,
                action: Move::Play(true),
                state_seq: 2,
            });
        }

        fn render(&mut self, frames: usize) -> Vec<f32> {
            let mut out = vec![1.0; frames * 2];
            self.renderer.render(&mut out, &info());
            out
        }

        fn count(&self, counter: &AtomicU64) -> u64 {
            counter.load(Ordering::Relaxed)
        }
    }

    /// The last frame of a second of sound, by when every control has settled.
    fn settled(harness: &mut Harness) -> [f32; 2] {
        let out = harness.render(24_000);
        [out[out.len() - 2], out[out.len() - 1]]
    }

    fn near(found: [f32; 2], wanted: [f32; 2]) {
        for (found, wanted) in found.into_iter().zip(wanted) {
            assert!((found - wanted).abs() < 2e-3, "{found} is not {wanted}");
        }
    }

    #[test]
    fn two_playing_decks_are_added_together() {
        let mut harness = Harness::new();
        harness.playing(0, 48_000, 0.25, -0.25);
        harness.playing(1, 48_000, 0.125, 0.125);
        near(settled(&mut harness), [0.375, -0.125]);
    }

    #[test]
    fn faders_and_the_crossfader_take_a_deck_out_of_the_master() {
        let mut harness = Harness::new();
        harness.playing(0, 96_000, 0.25, 0.25);
        harness.playing(1, 96_000, 0.125, 0.125);
        harness.send(Control::Knob {
            deck: 0,
            knob: Knob::Fader,
            value: 0.0,
        });
        near(settled(&mut harness), [0.125, 0.125]);

        harness.send(Control::Knob {
            deck: 0,
            knob: Knob::Fader,
            value: 1.0,
        });
        harness.send(Control::Crossfader {
            position: -1.0,
            curve: CrossfaderCurve::Blend,
        });
        near(settled(&mut harness), [0.25, 0.25]);
    }

    #[test]
    fn a_cued_deck_is_heard_in_split_headphones_with_its_fader_down() {
        let mut harness = Harness::new();
        harness.playing(0, 48_000, 0.25, 0.25);
        harness.playing(1, 48_000, 0.125, 0.125);
        for (knob, value) in [(Knob::Fader, 0.0), (Knob::Phones, 1.0)] {
            harness.send(Control::Knob {
                deck: 1,
                knob,
                value,
            });
        }
        harness.send(Control::Phones {
            gain: 1.0,
            blend: 0.0,
            split: true,
        });
        near(settled(&mut harness), [0.125, 0.25]);
    }

    #[test]
    fn a_stopped_deck_is_silent_and_keeps_its_place() {
        let mut harness = Harness::new();
        harness.playing(0, 256, 0.5, 0.5);
        harness.send(Control::Move {
            deck: 0,
            action: Move::Play(false),
            state_seq: 3,
        });
        near(settled(&mut harness), [0.0, 0.0]);
        assert_eq!(
            harness.published.clock.read().decks[0].position_seconds,
            0.0
        );
    }

    #[test]
    fn the_clock_says_where_each_deck_was_before_the_buffer_and_the_latency() {
        let mut harness = Harness::new();
        harness.playing(0, 1_000, 0.1, 0.1);
        harness.render(256);
        harness.render(256);

        let reading = harness.published.clock.read();
        assert!((reading.decks[0].position_seconds - 256.0 / 48_000.0).abs() < 1e-9);
        assert!(reading.decks[0].playing && !reading.decks[1].playing);
        assert_eq!(reading.latency_ns, LATENCY_NS);
        assert_eq!(reading.rendered_frames, 256);
    }

    #[test]
    fn a_track_that_ends_stops_its_deck_without_an_underrun() {
        let mut harness = Harness::new();
        harness.playing(0, 100, 0.5, 0.5);
        harness.render(256);
        harness.render(256);

        assert_eq!(harness.count(&harness.published.counters.underruns), 0);
        assert!(!harness.published.clock.read().decks[0].playing);
    }

    #[test]
    fn loading_over_a_track_sends_the_old_one_back_to_be_freed() {
        let mut harness = Harness::new();
        harness.playing(0, 1_000, 0.5, 0.5);
        harness.render(64);
        while harness.retired.pop().is_ok() {}

        harness.playing(0, 1_000, 0.25, 0.25);
        harness.render(64);
        assert!(matches!(
            harness.retired.pop(),
            Ok(Retired::Track(Some(_), None))
        ));
    }

    #[test]
    fn the_tap_hears_a_deck_before_its_fader_and_the_recording_hears_the_master() {
        let mut harness = Harness::new();
        let (tap, mut tapped) = RingBuffer::new(96_000);
        let (recording, mut recorded) = RingBuffer::new(96_000);
        harness.send(Control::Tap(Some(tap)));
        harness.send(Control::Record(Some(recording)));
        harness.playing(0, 48_000, 0.25, 0.25);
        harness.send(Control::Knob {
            deck: 0,
            knob: Knob::Fader,
            value: 0.0,
        });
        settled(&mut harness);
        let last = |samples: &mut Consumer<f32>| {
            let mut last = [0.0; 2];
            while let (Ok(first), Ok(second)) = (samples.pop(), samples.pop()) {
                last = [first, second];
            }
            last
        };
        near(last(&mut tapped), [0.25, 0.0]);
        near(last(&mut recorded), [0.0, 0.0]);
    }

    #[test]
    fn mixing_two_decks_stays_far_inside_the_deadline() {
        let mut harness = Harness::new();
        for deck in 0..2 {
            harness.playing(deck, 480_000, 0.2, 0.1);
            harness.send(Control::Move {
                deck,
                action: Move::Tempo(1.03),
                state_seq: 3,
            });
        }
        harness.render(256);
        let started = Instant::now();
        for _ in 0..1_000 {
            harness.render(256);
        }
        let share = started.elapsed().as_secs_f64() / (1_000.0 * 256.0 / 48_000.0);
        assert!(share < 0.5, "takes {share} of the time it has");
    }

    #[test]
    fn the_first_callback_sizes_the_buffer_and_a_full_request_later_counts_as_starved() {
        let mut harness = Harness::new();
        harness
            .published
            .counters
            .period_frames
            .store(480, Ordering::Relaxed);

        harness.render(1056);
        harness.render(480);
        harness.render(800);
        harness.render(1056);

        let counters = &harness.published.counters;
        assert_eq!(counters.buffer_frames.load(Ordering::Relaxed), 1056);
        assert_eq!(harness.count(&counters.late_callbacks), 1);
        assert_eq!(harness.count(&counters.starved_callbacks), 1);
        assert_eq!(harness.count(&counters.callbacks), 4);
    }

    #[test]
    fn an_exclusive_stream_judges_late_and_starved_callbacks_by_the_time_between_them() {
        let mut harness = Harness::new();
        let period = Duration::from_micros(5_333);
        harness.renderer.event_period = Some(period);
        let start = Instant::now();

        harness.renderer.count(256, start);
        harness.renderer.count(256, start + period);
        harness
            .renderer
            .count(256, start + period * 2 + period * 3 / 4);
        harness.renderer.count(256, start + period * 5);

        let counters = &harness.published.counters;
        assert_eq!(harness.count(&counters.late_callbacks), 1);
        assert_eq!(harness.count(&counters.starved_callbacks), 1);
        assert_eq!(harness.count(&counters.callbacks), 4);
    }

    #[test]
    fn preview_ramps_smoothly_on_start_volume_change_pause_and_seek() {
        let mut harness = Harness::new();
        harness.send(Control::PreviewSetGain { gain: 0.8 });
        harness.send(Control::PreviewLoad {
            feed: preview_feed(2000, 1.0, -1.0, false),
            play: true,
        });

        let start = harness.render(480);
        // Starts ramped from near zero instead of jumping straight to 0.8.
        assert!(start[0].abs() < 0.05, "first sample {}", start[0]);
        assert!((start[start.len() - 2] - 0.8).abs() < 0.01);

        // Volume drop ramps smoothly without a single-sample step jump.
        harness.send(Control::PreviewSetGain { gain: 0.25 });
        let vol = harness.render(480);
        let prev = start[start.len() - 2];
        assert!((vol[0] - prev).abs() < 0.05);
        assert!((vol[vol.len() - 2] - 0.25).abs() < 0.01);

        // Pausing fades down to zero smoothly and stops advancing thereafter.
        harness.send(Control::PreviewPlay {
            playing: false,
            state_seq: 2,
        });
        let fade = harness.render(960);
        assert!((fade[0] - vol[vol.len() - 2]).abs() < 0.05);
        assert_eq!(fade[fade.len() - 2], 0.0);

        let paused = harness.render(128);
        assert!(paused.iter().all(|s| *s == 0.0));
        let played_while_paused = harness.published.clock.read().preview_played_frames;
        harness.render(128);
        assert_eq!(
            harness.published.clock.read().preview_played_frames,
            played_while_paused
        );

        // Seeking over an active stream retires the displaced feed cleanly.
        harness.send(Control::PreviewLoad {
            feed: preview_feed(500, 0.5, 0.5, false),
            play: true,
        });
        harness.render(64);
        assert!(matches!(harness.retired.pop(), Ok(Retired::Preview(_))));
    }

    #[test]
    fn swapping_tracks_crossfades_to_the_latest_and_retires_the_skipped_ones() {
        let mut harness = Harness::new();
        harness.send(Control::PreviewLoad {
            feed: preview_feed(2000, 0.8, 0.8, false),
            play: true,
        });
        let before = harness.render(480);

        // A held arrow key can land several loads between two callbacks.
        for level in [0.1, 0.2, -0.6] {
            harness.send(Control::PreviewLoad {
                feed: preview_feed(2000, level, level, false),
                play: true,
            });
        }
        let swap = harness.render(960);

        let mut previous = before[before.len() - 2];
        for frame in swap.as_chunks::<2>().0 {
            assert!(
                (frame[0] - previous).abs() < 0.05,
                "step from {previous} to {}",
                frame[0]
            );
            previous = frame[0];
        }
        assert!((swap[swap.len() - 2] + 0.6).abs() < 0.01);

        let mut retired = 0;
        while harness.retired.pop().is_ok() {
            retired += 1;
        }
        assert_eq!(retired, 3, "two skipped tracks and the faded one");
    }

    #[test]
    fn the_metronome_clicks_on_its_beat_sample_only_while_the_preview_plays() {
        let mut harness = Harness::new();
        harness.send(Control::PreviewLoad {
            feed: preview_feed(2000, 0.0, 0.0, false),
            play: true,
        });
        // 2 ms in at 48 kHz is frame 96.
        harness.send(Control::PreviewMetronome {
            beats: Some(MetronomeBeats {
                beats_s: vec![0.002, 0.05].into_boxed_slice(),
                first_downbeat: 0,
            }),
        });
        let out = harness.render(480);
        let sounding = out.chunks(2).position(|frame| frame[0] != 0.0);
        assert_eq!(sounding, Some(97));
        assert!(out.chunks(2).all(|frame| frame[0] == frame[1]));

        harness.send(Control::PreviewPlay {
            playing: false,
            state_seq: 2,
        });
        let paused = harness.render(2400);
        assert!(paused.iter().all(|sample| *sample == 0.0));

        harness.send(Control::PreviewMetronome { beats: None });
        harness.render(16);
        assert!(matches!(harness.retired.pop(), Ok(Retired::Metronome(_))));
    }

    #[test]
    fn preview_track_that_ends_stops_playing() {
        let mut harness = Harness::new();
        harness.send(Control::PreviewLoad {
            feed: preview_feed(64, 0.5, 0.5, true),
            play: true,
        });

        harness.render(128);
        harness.render(128);

        let clock = harness.published.clock.read();
        assert!(!clock.preview_playing);
        assert!(clock.preview_ended);
        assert_eq!(clock.preview_played_frames, 64);
        assert_eq!(harness.count(&harness.published.counters.underruns), 0);
    }

    #[test]
    fn preview_superseded_short_feed_retires_when_its_buffered_samples_run_out() {
        let mut harness = Harness::new();
        harness.send(Control::PreviewLoad {
            feed: preview_feed(320, 0.8, 0.8, false),
            play: true,
        });
        // Plays 288 of the 320 frames so `current_gain > 0.0` and only 32 frames remain.
        harness.render(288);
        assert!(harness.retired.pop().is_err());

        // Superseding with a new load moves the remaining 32 frames (`finished == false`) into
        // `fading_feed`, which runs dry during the 128-frame callback and retires at once.
        harness.send(Control::PreviewLoad {
            feed: preview_feed(256, 0.4, 0.4, false),
            play: true,
        });
        harness.render(128);
        assert!(matches!(harness.retired.pop(), Ok(Retired::Preview(_))));
    }
}

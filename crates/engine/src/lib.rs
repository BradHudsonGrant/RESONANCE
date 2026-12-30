//! Real-time audio: two decks and a mixer, played on the default output device.
//!
//! A deck's track is decoded into memory by a worker thread, and the audio callback in
//! `renderer` reads it from there, so a cue or a loop never waits for a decoder. The callback
//! reports through atomics and never allocates, locks, logs or does I/O. Its clock is the only
//! clock: deck positions come from what it has played and the latency the device reports.

mod decode;
mod dsp;
mod error;
mod metronome;
mod output;
mod playhead;
mod preview;
mod published;
mod reader;
mod recorder;
mod renderer;
mod track_audio;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use resonance_core::beat_map::BeatMap;
use resonance_core::deck::{ChannelState, DeckAction, MixerAction, MixerState};
use resonance_core::meter::PeakMeter;
use resonance_core::mixer::{crossfader_gains, eq_gain, fader_gain, gain};
use resonance_core::waveform::Waveform;
use rtrb::{Consumer, Producer, RingBuffer};

use crate::decode::Decoder;
use crate::metronome::MetronomeBeats;
use crate::output::Output;
use crate::playhead::Move;
use crate::preview::{PreviewFeed, PreviewWorker, WorkerRequest};
use crate::published::{ClockReading, DeckReading, Published};
use crate::recorder::Recorder;
use crate::renderer::{Control, Knob, Retired};
use crate::track_audio::TrackAudio;

pub use decode::track_waveform;
pub use error::EngineError;
pub use output::{Device, OutputMode, REQUESTED_BUFFER_FRAMES};

pub(crate) const DECKS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckId {
    A,
    B,
}

impl DeckId {
    pub const ALL: [DeckId; DECKS] = [DeckId::A, DeckId::B];

    pub fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
        }
    }
}

/// A deck as the control side knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckStatus {
    pub deck: DeckId,
    /// Changes with every load, so a view can tell one track's waveform from the next.
    /// Zero while the deck is empty.
    pub generation: u32,
    pub path: Option<PathBuf>,
    pub duration_seconds: f64,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixStatus {
    /// Missing until the first track is loaded opens the device.
    pub device: Option<Device>,
    pub decks: [DeckStatus; DECKS],
    pub mixer: MixerState,
    pub recording: Option<RecordingStatus>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingStatus {
    pub path: PathBuf,
    pub seconds: f64,
}

/// What is known about a track when it goes onto a deck.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    /// The beats, in seconds of the file.
    pub grid: Option<BeatMap>,
    /// Where the deck waits to start, and where its cue button returns to.
    pub cue_seconds: f64,
    pub trim_db: f64,
}

/// One reading of the decks, preview channel and audio thread, taken about 60 times a second.
#[derive(Debug, Clone, PartialEq)]
pub struct Telemetry {
    pub decks: [DeckTelemetry; DECKS],
    pub master: MasterTelemetry,
    pub preview: PreviewTelemetry,
    pub engine: EngineTelemetry,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MasterTelemetry {
    /// Left and right, from 0 at the meter's floor to 1 at full scale.
    pub meter: [f32; 2],
    /// How far the limiter has turned the master down since the last reading.
    pub limited_db: f32,
    /// Seconds recorded, while a recording runs.
    pub recorded_seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PreviewTelemetry {
    pub generation: u32,
    pub playing: bool,
    pub position_seconds: f64,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DeckTelemetry {
    pub generation: u32,
    pub playing: bool,
    pub keylock: bool,
    pub sync: bool,
    /// The position being heard at the moment of the reading.
    pub position_seconds: f64,
    pub duration_seconds: f64,
    /// Seconds of track played per second, zero while stopped.
    pub rate: f64,
    /// The speed the deck plays at, or would, against the track's own tempo.
    pub tempo: f64,
    /// Beats from the start of the grid at `position_seconds`.
    pub beat: Option<f64>,
    pub cue_seconds: f64,
    pub looping: Option<[f64; 2]>,
    /// Left and right after the EQ and before the fader, from 0 at the meter's floor to 1 at
    /// full scale.
    pub meter: [f32; 2],
    /// What the fader and crossfader let through to the master, as a linear gain.
    pub to_master: f32,
    /// How much of the track is in memory, from 0 to 1.
    pub decoded: f32,
}

/// Counts from the audio callback. Totals grow from the moment the device opened; the `window_`
/// values cover the time since the previous reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EngineTelemetry {
    pub sample_rate: u32,
    pub requested_buffer_frames: u32,
    pub period_frames: u32,
    pub buffer_frames: u32,
    pub callbacks: u64,
    pub underruns: u64,
    pub missing_frames: u64,
    pub late_callbacks: u64,
    pub starved_callbacks: u64,
    pub stream_errors: u64,
    /// Frames left out of a recording because the disk fell behind.
    pub unrecorded_frames: u64,
    pub window_min_frames: u32,
    pub window_max_frames: u32,
    pub window_max_callback_ns: u64,
}

/// Control-side snapshot of the Library preview player.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewStatus {
    pub generation: u32,
    pub path: Option<PathBuf>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
}

/// The decks and the device. Nothing is opened until the first track is loaded.
pub struct Mix {
    epoch: Instant,
    published: Arc<Published>,
    running: Mutex<Option<Running>>,
    /// Kept outside the running engine, so the mixer can be set before the device opens.
    mixer: Mutex<MixerState>,
    preview_volume_bits: AtomicU32,
    silent: bool,
    mode: OutputMode,
}

impl Default for Mix {
    fn default() -> Self {
        Self::new()
    }
}

struct Running {
    output: Output,
    controls: Producer<Control>,
    retired: Consumer<Retired>,
    decks: [Loaded; DECKS],
    recorder: Option<Recorder>,
    next_generation: u32,
    /// Each deck's, then the master's.
    meters: [[PeakMeter; 2]; DECKS + 1],
    last_reading_ns: u64,
    preview_worker: Option<PreviewWorker>,
    preview: PreviewLoaded,
}

#[derive(Default)]
struct PreviewLoaded {
    generation: u32,
    state_seq: u32,
    path: Option<PathBuf>,
    duration_ms: u64,
    desired_playing: bool,
    fallback_position_ms: u64,
    floor_position_seconds: f64,
    /// The metronome clicks on this file's beats.
    clicking: bool,
}

#[derive(Default)]
struct Loaded {
    generation: u32,
    state_seq: u32,
    /// What Play was last set to, until the callback has seen it.
    wanted_playing: bool,
    path: Option<PathBuf>,
    /// From the container until the waveform has counted every frame.
    stated_duration_seconds: f64,
    waveform: Option<Arc<OnceLock<Arc<Waveform>>>>,
    audio: Option<Arc<TrackAudio>>,
    grid: Option<Arc<BeatMap>>,
    abandoned: Option<Arc<AtomicBool>>,
}

impl Drop for Loaded {
    fn drop(&mut self) {
        if let Some(abandoned) = &self.abandoned {
            abandoned.store(true, Ordering::Relaxed);
        }
    }
}

impl Loaded {
    fn duration_seconds(&self) -> f64 {
        self.ready_waveform()
            .map(|waveform| waveform.duration_seconds())
            .unwrap_or(self.stated_duration_seconds)
    }

    fn ready_waveform(&self) -> Option<&Arc<Waveform>> {
        self.waveform.as_ref().and_then(|cell| cell.get())
    }

    fn frames(&self, seconds: f64) -> f64 {
        let rate = self
            .audio
            .as_ref()
            .map_or(48_000, |audio| audio.sample_rate);
        seconds * f64::from(rate)
    }

    fn decoded(&self) -> f32 {
        let Some(audio) = &self.audio else {
            return 0.0;
        };
        if audio.is_finished() {
            return 1.0;
        }
        let total = self.frames(self.stated_duration_seconds);
        if total > 0.0 {
            (audio.ready_frames() as f64 / total).min(1.0) as f32
        } else {
            0.0
        }
    }

    fn next_seq(&mut self) -> u32 {
        self.state_seq = self.state_seq.wrapping_add(1).max(1);
        self.state_seq
    }
}

impl Mix {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            published: Arc::new(Published::default()),
            running: Mutex::new(None),
            mixer: Mutex::new(MixerState::default()),
            preview_volume_bits: AtomicU32::new(1.0f32.to_bits()),
            silent: false,
            mode: OutputMode::Shared,
        }
    }

    /// Creates an engine that opens the device in `mode` when the first track is loaded.
    pub fn with_output_mode(mode: OutputMode) -> Self {
        Self {
            mode,
            ..Self::new()
        }
    }

    /// Creates an engine whose audio output thread ticks silently at 48 kHz without opening the
    /// host speaker hardware (for offline API and integration tests).
    #[doc(hidden)]
    pub fn new_silent() -> Self {
        Self {
            silent: true,
            ..Self::new()
        }
    }

    fn ensure_running<'a>(
        &self,
        running: &'a mut Option<Running>,
    ) -> Result<&'a mut Running, EngineError> {
        if running.is_none() {
            let opened = output::open(&self.published, self.epoch, self.silent, self.mode)?;
            let mut state = Running {
                output: opened.output,
                controls: opened.controls,
                retired: opened.retired,
                decks: Default::default(),
                recorder: None,
                next_generation: 1,
                meters: Default::default(),
                last_reading_ns: 0,
                preview_worker: None,
                preview: PreviewLoaded::default(),
            };
            let gain = f32::from_bits(self.preview_volume_bits.load(Ordering::Relaxed));
            state.send(Control::PreviewSetGain { gain })?;
            state.set_up_mixer(&self.mixer_state())?;
            *running = Some(state);
        }
        running.as_mut().ok_or(EngineError::OutputGone)
    }

    /// Puts a track on a deck, stopped at its cue, opening the device if this is the first.
    pub fn load(
        &self,
        deck: DeckId,
        path: &Path,
        options: LoadOptions,
    ) -> Result<MixStatus, EngineError> {
        let mut running = self.lock();
        let (loading, frames) = track_audio::load(path)?;
        let sample_rate = loading.audio.sample_rate;
        let state = self.ensure_running(&mut running)?;
        let index = deck.index();
        let grid = options
            .grid
            .map(|grid| Arc::new(grid.scaled(f64::from(sample_rate))));
        let generation = state.next_generation;
        state.next_generation = state.next_generation.wrapping_add(1).max(1);
        let state_seq = state.decks[index].next_seq();
        state.decks[index] = Loaded {
            generation,
            state_seq,
            wanted_playing: false,
            path: Some(path.to_owned()),
            stated_duration_seconds: frames
                .map_or(0.0, |frames| frames as f64 / f64::from(sample_rate)),
            waveform: Some(loading.waveform),
            audio: Some(Arc::clone(&loading.audio)),
            grid: grid.clone(),
            abandoned: Some(loading.abandoned),
        };
        let cue = state.decks[index].frames(options.cue_seconds.max(0.0));
        state.send(Control::Load {
            deck: index,
            audio: loading.audio,
            grid,
            cue,
            state_seq,
        })?;
        self.turn(state, index, DeckAction::Trim(options.trim_db))?;
        Ok(self.status_of(&running))
    }

    /// Gives a deck the beats of its track, in seconds, once they are known or corrected.
    pub fn set_grid(&self, deck: DeckId, grid: Option<BeatMap>) -> Result<(), EngineError> {
        let mut running = self.lock();
        let Some(state) = running.as_mut() else {
            return Ok(());
        };
        let loaded = &mut state.decks[deck.index()];
        let scale = loaded.frames(1.0);
        loaded.grid = grid.map(|grid| Arc::new(grid.scaled(scale)));
        let grid = loaded.grid.clone();
        state.send(Control::Grid {
            deck: deck.index(),
            grid,
        })
    }

    /// Does one thing to a deck or its side of the mixer. Before a track has been loaded only
    /// the mixer's controls do anything.
    pub fn act(&self, deck: DeckId, action: DeckAction) -> Result<(), EngineError> {
        let Some(action) = action.checked() else {
            return Ok(());
        };
        let index = deck.index();
        let mut running = self.lock();
        let quantise = self.mixer_state().quantise;
        if let Some(knob) = knob_of(action) {
            self.remember(index, action);
            return match running.as_mut() {
                Some(state) => state.send(Control::Knob {
                    deck: index,
                    knob: knob.0,
                    value: knob.1,
                }),
                None => Ok(()),
            };
        }
        let clock = self.published.clock.read();
        let Some(state) = running.as_ref().filter(|s| s.decks[index].path.is_some()) else {
            return Ok(());
        };
        let loaded = &state.decks[index];
        let playing = deck_playing(loaded, &clock, index);
        let moves: [Option<Move>; 2] = match action {
            DeckAction::Play(on) => [Some(Move::Play(on)), None],
            DeckAction::TogglePlay => [Some(Move::Play(!playing)), None],
            DeckAction::CuePress => [Some(Move::CuePress { snap: quantise }), None],
            DeckAction::CueRelease => [Some(Move::CueRelease), None],
            DeckAction::Seek(seconds) => {
                let to = loaded.frames(seconds);
                [
                    Some(Move::Seek {
                        to,
                        keep_beat: quantise,
                    }),
                    None,
                ]
            }
            DeckAction::HotCue(seconds) => {
                let to = loaded.frames(seconds);
                [
                    Some(Move::Seek {
                        to,
                        keep_beat: quantise,
                    }),
                    Some(Move::Play(true)),
                ]
            }
            DeckAction::BeatJump(beats) => [Some(Move::BeatJump(beats)), None],
            DeckAction::Tempo(ratio) => [Some(Move::Tempo(ratio)), None],
            DeckAction::Nudge(share) => [Some(Move::Nudge(share)), None],
            DeckAction::Keylock(on) => [Some(Move::Keylock(on)), None],
            DeckAction::Sync(on) => [Some(Move::Sync(on)), None],
            DeckAction::LoopBeats(beats) => [Some(Move::LoopBeats(beats)), None],
            DeckAction::LoopIn => [Some(Move::LoopIn { snap: quantise }), None],
            DeckAction::LoopOut => [Some(Move::LoopOut { snap: quantise }), None],
            DeckAction::LoopScale(scale) => [Some(Move::LoopScale(scale)), None],
            DeckAction::LoopToggle => [Some(Move::LoopToggle), None],
            DeckAction::Slip(on) => [Some(Move::Slip(on)), None],
            DeckAction::Touch(on) => [Some(Move::Touch(on)), None],
            DeckAction::Drag(seconds) => [Some(Move::Drag(loaded.frames(seconds))), None],
            // `knob_of` has taken these.
            DeckAction::Trim(_)
            | DeckAction::Eq(..)
            | DeckAction::Filter(_)
            | DeckAction::Fader(_)
            | DeckAction::Echo(_)
            | DeckAction::EchoBeats(_)
            | DeckAction::Phones(_) => [None, None],
        };
        let starts = moves
            .iter()
            .flatten()
            .any(|action| matches!(action, Move::Play(true) | Move::CuePress { .. }));
        if starts && !playing && !self.mixer_state().channels.iter().any(|side| side.phones) {
            // With headphones in use the preview is only heard there, so it can carry on.
            self.set_preview_playing_locked(&mut running, false)?;
        }
        let Some(state) = running.as_mut() else {
            return Ok(());
        };
        for action in moves.into_iter().flatten() {
            let state_seq = state.decks[index].next_seq();
            state.decks[index].wanted_playing = match action {
                Move::Play(on) => on,
                _ => playing,
            };
            state.send(Control::Move {
                deck: index,
                action,
                state_seq,
            })?;
        }
        Ok(())
    }

    pub fn play(&self, deck: DeckId, playing: bool) -> Result<MixStatus, EngineError> {
        self.act(deck, DeckAction::Play(playing))?;
        Ok(self.status())
    }

    /// Moves one of the mixer's shared controls.
    pub fn mix(&self, action: MixerAction) -> Result<(), EngineError> {
        let Some(action) = action.checked() else {
            return Ok(());
        };
        let mut running = self.lock();
        let mixer = {
            let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
            match action {
                MixerAction::Crossfader(position) => mixer.crossfader = position,
                MixerAction::Curve(curve) => mixer.curve = curve,
                MixerAction::MasterDb(db) => mixer.master_db = db,
                MixerAction::PhonesDb(db) => mixer.phones_db = db,
                MixerAction::PhonesBlend(blend) => mixer.phones_blend = blend,
                MixerAction::PhonesSplit(split) => mixer.phones_split = split,
                MixerAction::Quantise(on) => mixer.quantise = on,
            }
            *mixer
        };
        match running.as_mut() {
            Some(state) => state.set_up_shared(&mixer),
            None => Ok(()),
        }
    }

    pub fn mixer_state(&self) -> MixerState {
        *self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turn(
        &self,
        state: &mut Running,
        deck: usize,
        action: DeckAction,
    ) -> Result<(), EngineError> {
        self.remember(deck, action);
        match knob_of(action) {
            Some((knob, value)) => state.send(Control::Knob { deck, knob, value }),
            None => Ok(()),
        }
    }

    fn remember(&self, deck: usize, action: DeckAction) {
        let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
        let channel = &mut mixer.channels[deck];
        match action {
            DeckAction::Trim(db) => channel.trim_db = db,
            DeckAction::Eq(band, position) => channel.eq[band.index()] = position,
            DeckAction::Filter(position) => channel.filter = position,
            DeckAction::Fader(position) => channel.fader = position,
            DeckAction::Echo(send) => channel.echo = send,
            DeckAction::EchoBeats(beats) => channel.echo_beats = beats,
            DeckAction::Phones(on) => channel.phones = on,
            _ => {}
        }
    }

    /// Starts sending both decks, after their EQ and before their faders, to whoever holds the
    /// returned end: one mono sample a deck for each frame. An earlier tap stops. `None` before
    /// the device is open.
    pub fn tap(&self) -> Result<Option<(u32, Consumer<f32>)>, EngineError> {
        let mut running = self.lock();
        let Some(state) = running.as_mut() else {
            return Ok(None);
        };
        let sample_rate = state.output.device.sample_rate;
        let (samples, taken) = RingBuffer::new(sample_rate as usize * DECKS);
        state.send(Control::Tap(Some(samples)))?;
        Ok(Some((sample_rate, taken)))
    }

    pub fn stop_tap(&self) -> Result<(), EngineError> {
        match self.lock().as_mut() {
            Some(state) => state.send(Control::Tap(None)),
            None => Ok(()),
        }
    }

    /// Records the master to a new WAV file at `path`.
    pub fn start_recording(&self, path: &Path) -> Result<MixStatus, EngineError> {
        let mut running = self.lock();
        let state = self.ensure_running(&mut running)?;
        if state.recorder.is_none() {
            let (recorder, samples) = Recorder::start(path, state.output.device.sample_rate)?;
            state.send(Control::Record(Some(samples)))?;
            state.recorder = Some(recorder);
        }
        Ok(self.status_of(&running))
    }

    /// Ends the recording and returns where it is and how long, or `None` when none was running.
    pub fn stop_recording(&self) -> Result<Option<RecordingStatus>, EngineError> {
        let mut running = self.lock();
        let Some(state) = running.as_mut() else {
            return Ok(None);
        };
        let Some(recorder) = state.recorder.take() else {
            return Ok(None);
        };
        state.send(Control::Record(None))?;
        let rate = f64::from(state.output.device.sample_rate.max(1));
        let path = recorder.path.clone();
        let frames = recorder.finish()?;
        Ok(Some(RecordingStatus {
            path,
            seconds: frames as f64 / rate,
        }))
    }

    /// True while either Mix deck is playing (immediately reflecting control changes before the
    /// next audio callback, and automatically clearing when a track reaches natural end-of-file).
    pub fn any_deck_playing(&self) -> bool {
        let running = self.lock();
        let Some(state) = running.as_ref() else {
            return false;
        };
        let clock = self.published.clock.read();
        (0..DECKS).any(|index| deck_playing(&state.decks[index], &clock, index))
    }

    /// Loads `path` into the preview channel at `start_ms` and begins playback, opening the
    /// shared audio device if needed.
    pub fn preview_load_and_play(
        &self,
        path: &Path,
        start_ms: u64,
        fallback_duration_ms: Option<u64>,
    ) -> Result<PreviewStatus, EngineError> {
        let decoder = Decoder::open(path)?;
        let decoded_duration_ms = decoder.duration_ms();
        let duration_ms = if decoded_duration_ms > 0 {
            decoded_duration_ms
        } else {
            fallback_duration_ms.unwrap_or(0)
        };
        let clamped_start = if duration_ms > 0 {
            start_ms.min(duration_ms)
        } else {
            start_ms
        };
        let mut running = self.lock();
        let state = self.ensure_running(&mut running)?;
        start_preview_feed(state, path, duration_ms, clamped_start, true, Some(decoder))?;
        Ok(self.preview_status_of(&running))
    }

    pub fn preview_toggle_play(&self) -> Result<PreviewStatus, EngineError> {
        let mut running = self.lock();
        let current = self.preview_status_of(&running);
        if current.path.is_none() {
            return Ok(current);
        }
        let clock = self.published.clock.read();
        let natural_eof = running.as_ref().is_some_and(|state| {
            clock.preview_generation == state.preview.generation
                && clock.preview_state_seq == state.preview.state_seq
                && clock.preview_ended
        });
        if current.playing {
            self.set_preview_playing_locked(&mut running, false)?;
        } else if natural_eof
            || (current.duration_ms > 0 && current.position_ms >= current.duration_ms)
        {
            self.seek_preview_locked(&mut running, 0, Some(true))?;
        } else {
            self.set_preview_playing_locked(&mut running, true)?;
        }
        Ok(self.preview_status_of(&running))
    }

    pub fn preview_pause(&self) -> Result<PreviewStatus, EngineError> {
        let mut running = self.lock();
        self.set_preview_playing_locked(&mut running, false)?;
        Ok(self.preview_status_of(&running))
    }

    pub fn preview_stop(&self) -> Result<PreviewStatus, EngineError> {
        let mut running = self.lock();
        if let Some(state) = running.as_ref()
            && state.preview.path.is_some()
        {
            self.seek_preview_locked(&mut running, 0, Some(false))?;
        }
        Ok(self.preview_status_of(&running))
    }

    pub fn preview_seek(&self, position_ms: u64) -> Result<PreviewStatus, EngineError> {
        let mut running = self.lock();
        let current = self.preview_status_of(&running);
        if current.path.is_none() {
            return Ok(current);
        }
        self.seek_preview_locked(&mut running, position_ms, Some(current.playing))?;
        Ok(self.preview_status_of(&running))
    }

    /// Clicks on `beats_s`, in seconds of `path`, while the preview plays `path`; `None` stops.
    /// Beat `first_downbeat` and every 4th from it get the higher click. Returns whether the
    /// metronome is clicking, which it is not when `path` is not the file in the preview.
    /// Loading another file into the preview stops it.
    pub fn preview_metronome(
        &self,
        path: &Path,
        beats: Option<(Vec<f64>, u32)>,
    ) -> Result<bool, EngineError> {
        let mut running = self.lock();
        let Some(state) = running.as_mut() else {
            return Ok(false);
        };
        let previewing = state.preview.path.as_deref() == Some(path);
        let beats = beats.filter(|_| previewing);
        let clicking = beats.is_some();
        if !clicking && !state.preview.clicking {
            return Ok(false);
        }
        state.send(Control::PreviewMetronome {
            beats: beats.map(|(beats_s, first_downbeat)| MetronomeBeats {
                beats_s: beats_s.into_boxed_slice(),
                first_downbeat,
            }),
        })?;
        state.preview.clicking = clicking;
        Ok(clicking)
    }

    pub fn preview_set_volume(&self, gain_linear: f32) -> Result<PreviewStatus, EngineError> {
        let clamped = if gain_linear.is_finite() {
            gain_linear.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.preview_volume_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
        let mut running = self.lock();
        if let Some(state) = running.as_mut() {
            state.send(Control::PreviewSetGain { gain: clamped })?;
        }
        Ok(self.preview_status_of(&running))
    }

    pub fn preview_status(&self) -> PreviewStatus {
        let mut running = self.lock();
        if let Some(state) = running.as_mut() {
            state.drop_retired();
        }
        self.preview_status_of(&running)
    }

    fn set_preview_playing_locked(
        &self,
        running: &mut Option<Running>,
        playing: bool,
    ) -> Result<(), EngineError> {
        let snap_ms = self.preview_status_of(running).position_ms;
        let Some(state) = running.as_mut() else {
            return Ok(());
        };
        if state.preview.path.is_none() {
            return Ok(());
        }
        state.preview.state_seq = state.preview.state_seq.wrapping_add(1).max(1);
        state.preview.desired_playing = playing;
        state.preview.fallback_position_ms = snap_ms;
        let state_seq = state.preview.state_seq;
        state.send(Control::PreviewPlay { playing, state_seq })
    }

    fn seek_preview_locked(
        &self,
        running: &mut Option<Running>,
        position_ms: u64,
        play_override: Option<bool>,
    ) -> Result<(), EngineError> {
        let current = self.preview_status_of(running);
        let Some(state) = running.as_mut() else {
            return Ok(());
        };
        let Some(path) = state.preview.path.clone() else {
            return Ok(());
        };
        let duration_ms = state.preview.duration_ms;
        let target_ms = if duration_ms > 0 {
            position_ms.min(duration_ms)
        } else {
            position_ms
        };
        let play = play_override.unwrap_or(current.playing);
        start_preview_feed(state, &path, duration_ms, target_ms, play, None)
    }

    fn preview_status_of(&self, running: &Option<Running>) -> PreviewStatus {
        let volume = f32::from_bits(self.preview_volume_bits.load(Ordering::Relaxed));
        let Some(state) = running.as_ref() else {
            return PreviewStatus {
                generation: 0,
                path: None,
                playing: false,
                position_ms: 0,
                duration_ms: 0,
                volume,
            };
        };
        let loaded = &state.preview;
        if loaded.path.is_none() {
            return PreviewStatus {
                generation: loaded.generation,
                path: None,
                playing: false,
                position_ms: 0,
                duration_ms: 0,
                volume,
            };
        }
        let clock = self.published.clock.read();
        let now_ns = nanos(self.epoch.elapsed());
        let reading = preview_telemetry_of(state, &clock, now_ns);
        let raw_ms = (reading.position_seconds.max(0.0) * 1000.0).round() as u64;
        let position_ms = if loaded.duration_ms > 0 {
            raw_ms.min(loaded.duration_ms)
        } else {
            raw_ms
        };
        PreviewStatus {
            generation: reading.generation,
            path: loaded.path.clone(),
            playing: reading.playing,
            position_ms,
            duration_ms: loaded.duration_ms,
            volume,
        }
    }

    pub fn status(&self) -> MixStatus {
        self.status_of(&self.lock())
    }

    /// `None` while no device is open.
    pub fn telemetry(&self) -> Option<Telemetry> {
        let mut running = self.lock();
        let state = running.as_mut()?;
        state.drop_retired();
        let clock = self.published.clock.read();
        let now_ns = nanos(self.epoch.elapsed());
        let elapsed_seconds = now_ns.saturating_sub(state.last_reading_ns) as f32 / 1e9;
        state.last_reading_ns = now_ns;
        let rate = f64::from(state.output.device.sample_rate.max(1));
        let mut meters = [[0.0; 2]; DECKS + 1];
        for (index, sides) in state.meters.iter_mut().enumerate() {
            for (channel, meter) in sides.iter_mut().enumerate() {
                meter.update(self.published.peaks.take(index, channel), elapsed_seconds);
                meters[index][channel] = meter.position();
            }
        }
        let mixer = self.mixer_state();
        let crossfader = crossfader_gains(mixer.crossfader, mixer.curve);
        let decks = std::array::from_fn(|index| {
            let loaded = &state.decks[index];
            let deck = &clock.decks[index];
            let duration_seconds = loaded.duration_seconds();
            let position_seconds = heard_position(deck, &clock, now_ns);
            let beat = loaded
                .grid
                .as_ref()
                .map(|grid| grid.beat_at(loaded.frames(position_seconds)));
            DeckTelemetry {
                generation: loaded.generation,
                playing: deck.playing,
                keylock: deck.keylock,
                sync: deck.sync,
                position_seconds: position_seconds.clamp(0.0, duration_seconds.max(0.0)),
                duration_seconds,
                rate: deck.rate,
                tempo: deck.tempo,
                beat,
                cue_seconds: deck.cue_seconds,
                looping: deck.looping,
                meter: meters[index],
                to_master: (fader_gain(mixer.channels[index].fader) * crossfader[index]) as f32,
                decoded: loaded.decoded(),
            }
        });
        let limiter_gain = self.published.take_limiter_gain();
        let master = MasterTelemetry {
            meter: meters[DECKS],
            limited_db: -20.0 * limiter_gain.max(1e-3).log10(),
            recorded_seconds: state
                .recorder
                .as_ref()
                .map(|recorder| recorder.frames() as f64 / rate),
        };
        let preview = preview_telemetry_of(state, &clock, now_ns);
        let counters = &self.published.counters;
        let total = |counter: &std::sync::atomic::AtomicU64| counter.load(Ordering::Relaxed);
        let window_min_frames = counters.window_min_frames.swap(u32::MAX, Ordering::Relaxed);
        Some(Telemetry {
            decks,
            master,
            preview,
            engine: EngineTelemetry {
                sample_rate: state.output.device.sample_rate,
                requested_buffer_frames: state.output.device.requested_buffer_frames,
                period_frames: state.output.device.period_frames,
                buffer_frames: counters.buffer_frames.load(Ordering::Relaxed),
                callbacks: total(&counters.callbacks),
                underruns: total(&counters.underruns),
                missing_frames: total(&counters.missing_frames),
                late_callbacks: total(&counters.late_callbacks),
                starved_callbacks: total(&counters.starved_callbacks),
                stream_errors: total(&counters.stream_errors),
                unrecorded_frames: total(&counters.unrecorded_frames),
                window_min_frames: if window_min_frames == u32::MAX {
                    0
                } else {
                    window_min_frames
                },
                window_max_frames: counters.window_max_frames.swap(0, Ordering::Relaxed),
                window_max_callback_ns: counters.window_max_cost_ns.swap(0, Ordering::Relaxed),
            },
        })
    }

    /// The deck's waveform with the generation it belongs to, once it has been worked out.
    pub fn waveform(&self, deck: DeckId) -> Option<(u32, Arc<Waveform>)> {
        let running = self.lock();
        let loaded = &running.as_ref()?.decks[deck.index()];
        loaded
            .ready_waveform()
            .map(|waveform| (loaded.generation, Arc::clone(waveform)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Running>> {
        // Every write under this lock leaves the state whole, so a panic elsewhere leaves
        // nothing half-done.
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn status_of(&self, running: &Option<Running>) -> MixStatus {
        let clock = self.published.clock.read();
        let deck = |id: DeckId| {
            let index = id.index();
            let loaded = running.as_ref().map(|state| &state.decks[index]);
            DeckStatus {
                deck: id,
                generation: loaded.map_or(0, |loaded| loaded.generation),
                path: loaded.and_then(|loaded| loaded.path.clone()),
                duration_seconds: loaded.map_or(0.0, Loaded::duration_seconds),
                playing: loaded.is_some_and(|loaded| deck_playing(loaded, &clock, index)),
            }
        };
        MixStatus {
            device: running.as_ref().map(|state| state.output.device.clone()),
            decks: DeckId::ALL.map(deck),
            mixer: self.mixer_state(),
            recording: running.as_ref().and_then(|state| {
                let recorder = state.recorder.as_ref()?;
                let rate = f64::from(state.output.device.sample_rate.max(1));
                Some(RecordingStatus {
                    path: recorder.path.clone(),
                    seconds: recorder.frames() as f64 / rate,
                })
            }),
        }
    }
}

/// The knob an action turns and the value the engine takes for it.
fn knob_of(action: DeckAction) -> Option<(Knob, f32)> {
    let (knob, value) = match action {
        DeckAction::Trim(db) => (Knob::Trim, gain(db)),
        DeckAction::Eq(band, position) => (Knob::Eq(band.index()), eq_gain(position)),
        DeckAction::Filter(position) => (Knob::Filter, position),
        DeckAction::Fader(position) => (Knob::Fader, fader_gain(position)),
        DeckAction::Echo(send) => (Knob::Echo, send),
        DeckAction::EchoBeats(beats) => (Knob::EchoBeats, beats),
        DeckAction::Phones(on) => (Knob::Phones, f64::from(u8::from(on))),
        _ => return None,
    };
    Some((knob, value as f32))
}

/// Every action that puts a channel's controls where `state` has them.
fn channel_actions(state: &ChannelState) -> [DeckAction; 9] {
    use resonance_core::mixer::EqBand;
    [
        DeckAction::Trim(state.trim_db),
        DeckAction::Eq(EqBand::Low, state.eq[0]),
        DeckAction::Eq(EqBand::Mid, state.eq[1]),
        DeckAction::Eq(EqBand::High, state.eq[2]),
        DeckAction::Filter(state.filter),
        DeckAction::Fader(state.fader),
        DeckAction::Echo(state.echo),
        DeckAction::EchoBeats(state.echo_beats),
        DeckAction::Phones(state.phones),
    ]
}

/// Where a deck is being heard now: where the callback left it, moved on by the time since and
/// back by the device's latency, and kept inside a running loop.
fn heard_position(deck: &DeckReading, clock: &ClockReading, now_ns: u64) -> f64 {
    if !deck.playing {
        return deck.position_seconds;
    }
    let heard_from_ns = clock.anchor_ns.saturating_add(clock.latency_ns);
    let since = (now_ns as f64 - heard_from_ns as f64) / 1e9;
    let position = deck.position_seconds + since * deck.rate;
    match deck.looping {
        Some([start, end]) if deck.position_seconds >= start && deck.position_seconds < end => {
            start + (position - start).rem_euclid(end - start)
        }
        _ => position,
    }
}

fn deck_playing(loaded: &Loaded, clock: &ClockReading, index: usize) -> bool {
    if loaded.path.is_none() {
        false
    } else if clock.decks[index].state_seq == loaded.state_seq {
        clock.decks[index].playing
    } else {
        loaded.wanted_playing
    }
}

impl Running {
    fn set_up_mixer(&mut self, mixer: &MixerState) -> Result<(), EngineError> {
        for (deck, channel) in mixer.channels.iter().enumerate() {
            for action in channel_actions(channel) {
                if let Some((knob, value)) = knob_of(action) {
                    self.send(Control::Knob { deck, knob, value })?;
                }
            }
        }
        self.set_up_shared(mixer)
    }

    fn set_up_shared(&mut self, mixer: &MixerState) -> Result<(), EngineError> {
        self.send(Control::Crossfader {
            position: mixer.crossfader as f32,
            curve: mixer.curve,
        })?;
        self.send(Control::Master {
            gain: gain(mixer.master_db) as f32,
        })?;
        self.send(Control::Phones {
            gain: gain(mixer.phones_db) as f32,
            blend: mixer.phones_blend as f32,
            split: mixer.phones_split,
        })
    }

    fn send(&mut self, control: Control) -> Result<(), EngineError> {
        self.drop_retired();
        self.controls
            .push(control)
            .map_err(|_| EngineError::AudioStalled)
    }

    fn drop_retired(&mut self) {
        while let Ok(retired) = self.retired.pop() {
            drop(retired);
        }
    }
}

fn clock_position_seconds(
    played_frames: u64,
    playing: bool,
    sample_rate: f64,
    now_ns: u64,
    clock: &ClockReading,
) -> f64 {
    let played_seconds = played_frames as f64 / sample_rate;
    if playing {
        let heard_from_ns = clock.anchor_ns.saturating_add(clock.latency_ns);
        played_seconds + (now_ns as f64 - heard_from_ns as f64) / 1e9
    } else {
        played_seconds
    }
}

fn preview_telemetry_of(state: &Running, clock: &ClockReading, now_ns: u64) -> PreviewTelemetry {
    let loaded = &state.preview;
    if loaded.path.is_none() {
        return PreviewTelemetry::default();
    }
    let duration_seconds = loaded.duration_ms as f64 / 1000.0;
    let (playing, position_seconds) = if clock.preview_generation == loaded.generation
        && clock.preview_state_seq == loaded.state_seq
    {
        let rate = f64::from(state.output.device.sample_rate.max(1));
        if clock.preview_ended {
            let ended_pos = if duration_seconds > 0.0 {
                duration_seconds
            } else {
                clock.preview_played_frames as f64 / rate
            };
            (false, ended_pos)
        } else {
            let pos = clock_position_seconds(
                clock.preview_played_frames,
                clock.preview_playing,
                rate,
                now_ns,
                clock,
            )
            .max(loaded.floor_position_seconds);
            (clock.preview_playing, pos)
        }
    } else {
        (
            loaded.desired_playing,
            loaded.fallback_position_ms as f64 / 1000.0,
        )
    };
    let clamped = if duration_seconds > 0.0 {
        position_seconds.clamp(0.0, duration_seconds)
    } else {
        position_seconds.max(0.0)
    };
    PreviewTelemetry {
        generation: loaded.generation,
        playing,
        position_seconds: clamped,
        duration_seconds,
    }
}

fn start_preview_feed(
    state: &mut Running,
    path: &Path,
    duration_ms: u64,
    start_ms: u64,
    play: bool,
    initial_decoder: Option<Decoder>,
) -> Result<(), EngineError> {
    if state.preview_worker.is_none() {
        state.preview_worker = Some(PreviewWorker::spawn()?);
    }
    let sample_rate = state.output.device.sample_rate;
    let (producer, samples) = RingBuffer::new(preview::buffer_capacity(sample_rate));
    let finished = Arc::new(AtomicBool::new(false));
    let generation = state.preview.generation.wrapping_add(1).max(1);
    let state_seq = state.preview.state_seq.wrapping_add(1).max(1);
    let start_frame = preview::start_frame_for_ms(start_ms, sample_rate);

    if let Some(worker) = state.preview_worker.as_ref() {
        worker.enqueue(WorkerRequest {
            generation,
            path: path.to_owned(),
            start_ms,
            output_rate: sample_rate,
            producer,
            finished: Arc::clone(&finished),
            initial_decoder,
        });
    }
    let clicking = state.preview.clicking && state.preview.path.as_deref() == Some(path);
    if state.preview.clicking && !clicking {
        state.send(Control::PreviewMetronome { beats: None })?;
    }
    state.send(Control::PreviewLoad {
        feed: PreviewFeed {
            samples,
            finished,
            start_frame,
            generation,
            state_seq,
        },
        play,
    })?;
    state.preview = PreviewLoaded {
        generation,
        state_seq,
        path: Some(path.to_owned()),
        duration_ms,
        desired_playing: play,
        fallback_position_ms: start_ms,
        floor_position_seconds: start_ms as f64 / 1000.0,
        clicking,
    };
    Ok(())
}

fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::thread;

    use resonance_fixtures::signal::Signal;

    use super::*;

    fn test_file(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/engine-mix");
        fs::create_dir_all(&folder).unwrap();
        folder.join(name)
    }

    /// The preview once it has played past `position_ms`, or after 5 seconds of waiting for it.
    fn once_past(mix: &Mix, position_ms: u64) -> PreviewStatus {
        let started = Instant::now();
        loop {
            let status = mix.preview_status();
            if status.position_ms > position_ms || started.elapsed() > Duration::from_secs(5) {
                return status;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn preview_load_seek_toggle_volume_and_mix_handoff_work_silently() {
        let path = test_file("preview-mix.wav");
        Signal::tone(440.0, 2.0, -6.0, 44_100)
            .write_wav(&path)
            .unwrap();

        let mix = Mix::new_silent();
        let initial = mix.preview_set_volume(0.6).unwrap();
        assert!(!initial.playing);
        assert_eq!(initial.volume, 0.6);

        let loaded = mix.preview_load_and_play(&path, 0, None).unwrap();
        assert!(loaded.playing);
        assert_eq!(loaded.duration_ms, 2_000);
        assert_eq!(loaded.volume, 0.6);

        let advanced = once_past(&mix, 0);
        assert!(advanced.playing);
        assert!(advanced.position_ms > 0);

        let sought = mix.preview_seek(1_200).unwrap();
        assert!(sought.playing);
        assert!(sought.position_ms >= 1_200);

        let paused = mix.preview_toggle_play().unwrap();
        assert!(!paused.playing);

        let resumed = mix.preview_toggle_play().unwrap();
        assert!(resumed.playing);

        mix.load(DeckId::A, &path, LoadOptions::default()).unwrap();
        mix.play(DeckId::A, true).unwrap();
        assert!(!mix.preview_status().playing);
    }

    #[test]
    fn swapping_preview_tracks_plays_the_last_one_from_its_start() {
        let first = test_file("swap-first.wav");
        let second = test_file("swap-second.wav");
        Signal::tone(440.0, 2.0, -6.0, 44_100)
            .write_wav(&first)
            .unwrap();
        Signal::tone(880.0, 2.0, -6.0, 44_100)
            .write_wav(&second)
            .unwrap();

        let mix = Mix::new_silent();
        let started = mix.preview_load_and_play(&first, 0, None).unwrap();
        thread::sleep(Duration::from_millis(30));

        let mut last = started.clone();
        for swap in 0..20 {
            let path = if swap % 2 == 0 { &second } else { &first };
            last = mix.preview_load_and_play(path, 600, None).unwrap();
        }
        assert_eq!(last.generation, started.generation + 20);
        assert_eq!(last.path.as_deref(), Some(first.as_path()));
        assert!(last.playing);

        let playing = once_past(&mix, 600);
        assert_eq!(playing.generation, last.generation);
        assert!(playing.playing);
        assert!(playing.position_ms > 600, "{}", playing.position_ms);
    }

    #[test]
    fn preview_restarts_from_zero_after_reaching_natural_eof() {
        let path = test_file("preview-eof.wav");
        Signal::tone(440.0, 0.12, -6.0, 44_100)
            .write_wav(&path)
            .unwrap();

        let mix = Mix::new_silent();
        mix.preview_load_and_play(&path, 0, None).unwrap();

        let started = Instant::now();
        while mix.preview_status().playing {
            assert!(
                started.elapsed() < Duration::from_secs(3),
                "preview did not finish"
            );
            thread::sleep(Duration::from_millis(15));
        }

        let ended = mix.preview_status();
        assert!(!ended.playing);
        assert_eq!(ended.position_ms, ended.duration_ms);

        let replayed = mix.preview_toggle_play().unwrap();
        assert!(replayed.playing);
        assert!(replayed.position_ms < ended.duration_ms);
    }
}

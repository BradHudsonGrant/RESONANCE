//! Where a deck is in its track and how it moves: tempo, keylock, loops, cues, sync and a hand on
//! the platter. It runs in the audio callback and works in the track's own frames.
//!
//! Keylock plays the track at its recorded pitch and makes up the tempo difference by jumping a
//! few milliseconds now and then to a place where the waveform lines up. At DJ tempo changes that
//! is about three joins a second, so nearly all of what is heard is the recording untouched. The
//! joins are put in the gap before a beat, which brings each kick in on time.

use std::sync::Arc;

use resonance_core::beat_map::{BeatMap, phase_gap};
use resonance_core::mixer::beat_multiple;

use crate::dsp::Frame;
use crate::track_audio::TrackAudio;

/// The most frames rendered between looks at the tempo, the sync and the keylock.
pub(crate) const BLOCK: usize = 64;

const TAPS: usize = 16;
const PHASES: usize = 256;

/// A windowed-sinc table for reading between samples.
pub(crate) struct Kernel {
    rows: Box<[[f32; TAPS]]>,
}

impl Kernel {
    pub fn new() -> Self {
        let half = (TAPS / 2) as f64;
        let rows = (0..=PHASES)
            .map(|phase| {
                let fraction = phase as f64 / PHASES as f64;
                let mut row = [0.0f64; TAPS];
                for (tap, weight) in row.iter_mut().enumerate() {
                    let x = tap as f64 - (half - 1.0) - fraction;
                    let sinc = if x.abs() < 1e-9 {
                        1.0
                    } else {
                        let angle = std::f64::consts::PI * x;
                        angle.sin() / angle
                    };
                    // A Blackman-Harris window over the 16 taps.
                    let t = (x + half) / (2.0 * half);
                    let turn = std::f64::consts::TAU * t;
                    let window = if (0.0..=1.0).contains(&t) {
                        0.358_75 - 0.488_29 * turn.cos() + 0.141_28 * (2.0 * turn).cos()
                            - 0.011_68 * (3.0 * turn).cos()
                    } else {
                        0.0
                    };
                    *weight = sinc * window;
                }
                let sum: f64 = row.iter().sum();
                row.map(|weight| (weight / sum) as f32)
            })
            .collect();
        Self { rows }
    }

    fn read(&self, audio: &TrackAudio, position: f64, ready: u64) -> Frame {
        let base = position.floor();
        let fraction = position - base;
        let base = base as i64;
        if fraction == 0.0 {
            return audio.frame(base, ready);
        }
        let place = fraction * PHASES as f64;
        let row = place as usize;
        let between = (place - row as f64) as f32;
        let (near, far) = (&self.rows[row], &self.rows[row + 1]);
        let first = base - (TAPS as i64 / 2 - 1);
        let mut output = [0.0; 2];
        for tap in 0..TAPS {
            let weight = near[tap] + (far[tap] - near[tap]) * between;
            let [left, right] = audio.frame(first + tap as i64, ready);
            output[0] += left * weight;
            output[1] += right * weight;
        }
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Loop {
    pub start: f64,
    pub end: f64,
}

/// What a deck is told to do between callbacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Move {
    Play(bool),
    /// To a place in the track, in frames.
    Seek {
        to: f64,
        keep_beat: bool,
    },
    BeatJump(f64),
    CuePress {
        snap: bool,
    },
    CueRelease,
    Tempo(f64),
    Nudge(f64),
    Keylock(bool),
    Sync(bool),
    LoopBeats(f64),
    LoopIn {
        snap: bool,
    },
    LoopOut {
        snap: bool,
    },
    LoopScale(f64),
    LoopToggle,
    Slip(bool),
    /// A hand on the platter, or off it.
    Touch(bool),
    /// How far the hand has moved the record, in frames of the track.
    Drag(f64),
}

/// The beat another deck is on, for this one to follow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lead {
    pub beat: f64,
    /// Beats per output frame.
    pub speed: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone, Copy)]
struct Fade {
    /// The sound being faded out: where it is read and how fast. `None` fades in from silence.
    from: Option<(f64, f64)>,
    at: u32,
    length: u32,
    /// The two sounds line up, so they are mixed by amplitude rather than power.
    aligned: bool,
}

/// Long enough to hide a cut between unrelated places in a track.
const JUMP_FADE_FRAMES: u32 = 240;
/// Short enough to leave the front of a kick alone.
const START_FADE_FRAMES: u32 = 32;
const JOIN_FADE_FRAMES: u32 = 384;

/// Joins are looked for once the sound is this far from where it should be, in seconds.
const JOIN_WANTED: f64 = 0.004;
/// Past this a join is made wherever the track is.
const JOIN_NEEDED: f64 = 0.013;
/// How far around the right place a join is looked for, in seconds.
const JOIN_SEARCH: f64 = 0.012;
const JOIN_STEP: usize = 4;
const JOIN_POINTS: usize = 128;
/// Keylock lets go outside these rates, where the joins would run into each other.
const KEYLOCK_RATES: std::ops::RangeInclusive<f64> = 0.5..=2.0;

/// A synced deck further out than this jumps into place; nearer, it glides.
const SYNC_JUMP_BEATS: f64 = 0.03;
/// How long a small phase error takes to close, in seconds.
const SYNC_GLIDE_SECONDS: f64 = 0.35;
const SYNC_MOST_CORRECTION: f64 = 0.04;

/// How quickly the record follows the hand, in seconds.
const TOUCH_TAU_SECONDS: f64 = 0.012;
const TOUCH_MOST_RATE: f64 = 12.0;
/// How quickly the platter picks up again when the hand lets go.
const RELEASE_TAU_SECONDS: f64 = 0.03;

pub(crate) struct Playhead {
    audio: Option<Arc<TrackAudio>>,
    grid: Option<Arc<BeatMap>>,
    output_rate: f64,
    /// Track frames per output frame at the track's own tempo.
    frames_per_output: f64,
    pub playing: bool,
    /// Where the deck is, whatever keylock is doing.
    position: f64,
    /// Where the sound is read. It differs from `position` only while keylock is making up time.
    read_at: f64,
    fade: Option<Fade>,
    tempo: f64,
    nudge: f64,
    /// The rate the deck is moving at now.
    rate: f64,
    pub keylock: bool,
    pub sync: bool,
    /// Beats the user has pushed a synced deck away from its grid, to correct it by ear.
    sync_offset: f64,
    /// True once the deck has found the other's beat, until something moves it off.
    locked: bool,
    pub looping: Option<Loop>,
    last_loop: Option<Loop>,
    loop_in: Option<f64>,
    cue: f64,
    /// Held down on the cue point.
    auditioning: bool,
    /// Where the track would be had the deck not looped or jumped while slip is on.
    slip: Option<f64>,
    touched: bool,
    touch_target: f64,
    /// Counts output frames since the deck started, so the longer-running deck leads.
    pub running_for: u64,
}

impl Playhead {
    pub fn new(output_rate: u32) -> Self {
        Self {
            audio: None,
            grid: None,
            output_rate: f64::from(output_rate.max(1)),
            frames_per_output: 1.0,
            playing: false,
            position: 0.0,
            read_at: 0.0,
            fade: None,
            tempo: 1.0,
            nudge: 0.0,
            rate: 1.0,
            keylock: true,
            sync: false,
            sync_offset: 0.0,
            locked: false,
            looping: None,
            last_loop: None,
            loop_in: None,
            cue: 0.0,
            auditioning: false,
            slip: None,
            touched: false,
            touch_target: 0.0,
            running_for: 0,
        }
    }

    /// Puts a track on, stopped at `cue`, and gives back the one it replaces to be freed off the
    /// audio thread. Tempo, keylock and sync stay as the DJ left them.
    pub fn load(
        &mut self,
        audio: Arc<TrackAudio>,
        grid: Option<Arc<BeatMap>>,
        cue: f64,
    ) -> (Option<Arc<TrackAudio>>, Option<Arc<BeatMap>>) {
        self.frames_per_output = f64::from(audio.sample_rate) / self.output_rate;
        self.playing = false;
        self.fade = None;
        self.position = cue;
        self.read_at = cue;
        self.cue = cue;
        self.nudge = 0.0;
        self.rate = self.tempo;
        self.sync_offset = 0.0;
        self.locked = false;
        self.looping = None;
        self.last_loop = None;
        self.loop_in = None;
        self.auditioning = false;
        self.slip = None;
        self.touched = false;
        self.running_for = 0;
        (
            self.audio.replace(audio),
            std::mem::replace(&mut self.grid, grid),
        )
    }

    pub fn set_grid(&mut self, grid: Option<Arc<BeatMap>>) -> Option<Arc<BeatMap>> {
        self.locked = false;
        std::mem::replace(&mut self.grid, grid)
    }

    pub fn is_loaded(&self) -> bool {
        self.audio.is_some()
    }

    /// Where the deck is, in seconds of the track.
    pub fn seconds(&self) -> f64 {
        self.to_seconds(self.position)
    }

    pub fn to_seconds(&self, frames: f64) -> f64 {
        frames / (self.frames_per_output * self.output_rate)
    }

    pub fn cue_seconds(&self) -> f64 {
        self.to_seconds(self.cue)
    }

    /// How fast the track runs against its own tempo.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn beat(&self) -> Option<f64> {
        self.grid.as_ref().map(|grid| grid.beat_at(self.position))
    }

    /// The beat as another deck follows it. Only a playing deck with a grid leads.
    pub fn lead(&self) -> Option<Lead> {
        let grid = self.grid.as_ref().filter(|_| self.playing)?;
        let period = grid.period_at(self.position);
        let speed = self.rate * self.frames_per_output / period;
        (speed > 0.0).then_some(Lead {
            beat: grid.beat_at(self.position),
            speed,
            bpm: speed * self.output_rate * 60.0,
        })
    }

    /// Output frames in one beat at the current tempo.
    pub fn beat_length(&self) -> Option<f64> {
        let grid = self.grid.as_ref()?;
        (self.rate > 0.0)
            .then(|| grid.period_at(self.position) / (self.frames_per_output * self.rate))
    }

    fn reading_step(&self) -> f64 {
        if self.keylocked() {
            self.frames_per_output
        } else {
            self.frames_per_output * self.rate
        }
    }

    fn keylocked(&self) -> bool {
        self.keylock && !self.touched && KEYLOCK_RATES.contains(&self.rate)
    }

    fn fade_from_here(&mut self, length: u32) {
        let from = match self.fade {
            // Cut short, keep whichever sound was the louder of the two.
            Some(Fade {
                from: Some(from),
                at,
                length,
                ..
            }) if at * 2 < length => Some(from),
            _ => (self.playing || self.touched).then(|| (self.read_at, self.reading_step())),
        };
        self.fade = Some(Fade {
            from,
            at: 0,
            length,
            aligned: false,
        });
    }

    fn jump(&mut self, to: f64) {
        self.fade_from_here(JUMP_FADE_FRAMES);
        self.position = to;
        self.read_at = to;
        self.locked = false;
    }

    fn stop(&mut self) {
        if self.playing {
            self.fade_from_here(JUMP_FADE_FRAMES);
            self.playing = false;
            self.read_at = self.position;
        }
        self.slip = None;
    }

    fn start(&mut self) {
        if self.playing || self.audio.is_none() {
            return;
        }
        self.playing = true;
        self.locked = false;
        self.running_for = 0;
        self.rate = self.tempo;
        self.fade = Some(Fade {
            from: None,
            at: 0,
            length: START_FADE_FRAMES,
            aligned: false,
        });
    }

    fn snapped(&self, position: f64, snap: bool) -> f64 {
        match &self.grid {
            Some(grid) if snap => grid.position_of(grid.nearest_step(grid.beat_at(position), 1.0)),
            _ => position,
        }
    }

    /// Moves by a count of beats, at 120 BPM when the track has no grid.
    fn beats_from(&self, position: f64, beats: f64) -> f64 {
        match &self.grid {
            Some(grid) => grid.position_of(grid.beat_at(position) + beats),
            None => position + beats * 0.5 * self.frames_per_output * self.output_rate,
        }
    }

    pub fn act(&mut self, action: Move) {
        match action {
            Move::Play(true) => {
                self.auditioning = false;
                self.start();
            }
            Move::Play(false) => self.stop(),
            Move::Seek { to, keep_beat } => {
                let to = match &self.grid {
                    Some(grid) if keep_beat && self.playing => {
                        let now = grid.beat_at(self.position);
                        grid.position_of(grid.beat_at(to) + (now - now.round()))
                    }
                    _ => to,
                };
                self.looping = None;
                self.jump(to);
            }
            Move::BeatJump(beats) => {
                let to = self.beats_from(self.position, beats);
                if let Some(active) = self.looping {
                    let shift = to - self.position;
                    self.set_loop(Loop {
                        start: active.start + shift,
                        end: active.end + shift,
                    });
                }
                self.jump(to);
            }
            Move::CuePress { snap } => {
                if self.playing && !self.auditioning {
                    self.stop();
                    self.looping = None;
                    self.jump(self.cue);
                } else if (self.position - self.cue).abs() < 2.0 {
                    self.start();
                    self.auditioning = self.playing;
                } else {
                    self.cue = self.snapped(self.position, snap).max(0.0);
                    self.position = self.cue;
                    self.read_at = self.cue;
                }
            }
            Move::CueRelease => {
                if self.auditioning {
                    self.auditioning = false;
                    self.stop();
                    self.position = self.cue;
                    self.read_at = self.cue;
                }
            }
            Move::Tempo(tempo) => self.tempo = tempo.clamp(0.25, 4.0),
            Move::Nudge(nudge) => self.nudge = nudge.clamp(-0.5, 0.5),
            Move::Keylock(on) => {
                self.keylock = on;
                if self.playing && (self.read_at - self.position).abs() > 1.0 {
                    self.fade_from_here(JOIN_FADE_FRAMES);
                }
                self.read_at = self.position;
            }
            Move::Sync(on) => {
                if !on && self.sync {
                    // Holds the tempo it was following, so letting go is not heard.
                    self.tempo = self.rate;
                }
                self.sync = on;
                self.sync_offset = 0.0;
                self.locked = false;
            }
            Move::LoopBeats(beats) => {
                let step = beats.min(1.0);
                let start = match &self.grid {
                    Some(grid) => {
                        let from = grid.first_downbeat() as f64;
                        let beat = grid.beat_at(self.position);
                        // A press a moment early still means the beat about to land.
                        grid.position_of(from + ((beat - from) / step + 0.1).floor() * step)
                    }
                    None => self.position,
                };
                self.set_loop(Loop {
                    start,
                    end: self.beats_from(start, beats),
                });
            }
            Move::LoopIn { snap } => self.loop_in = Some(self.snapped(self.position, snap)),
            Move::LoopOut { snap } => {
                if let Some(start) = self.loop_in.take() {
                    self.set_loop(Loop {
                        start,
                        end: self.snapped(self.position, snap),
                    });
                }
            }
            Move::LoopScale(scale) => {
                if let Some(active) = self.looping {
                    self.set_loop(Loop {
                        start: active.start,
                        end: active.start + (active.end - active.start) * scale,
                    });
                }
            }
            Move::LoopToggle => {
                if self.looping.take().is_some() {
                    self.catch_up();
                } else if let Some(last) = self.last_loop {
                    self.set_loop(last);
                    if self.position >= last.end {
                        self.jump(last.start);
                    }
                }
            }
            Move::Slip(on) => {
                if on {
                    self.slip = self.playing.then_some(self.position);
                } else {
                    self.looping = None;
                    self.catch_up();
                    self.slip = None;
                }
            }
            Move::Touch(on) => {
                if on && !self.touched {
                    self.touched = true;
                    self.touch_target = self.position;
                    self.read_at = self.position;
                    if !self.playing {
                        self.rate = 0.0;
                    }
                } else if !on && self.touched {
                    self.touched = false;
                    self.locked = false;
                    self.read_at = self.position;
                }
            }
            Move::Drag(frames) => {
                if self.touched {
                    self.touch_target += frames;
                } else {
                    self.position += frames;
                    self.read_at = self.position;
                }
            }
        }
    }

    /// Back to where the track would have been, when slip has been keeping count.
    fn catch_up(&mut self) {
        if let Some(there) = self.slip {
            self.jump(there);
        }
    }

    fn set_loop(&mut self, wanted: Loop) {
        // Shorter than a 32nd note at 174 BPM is a buzz, not a loop.
        let shortest = 0.02 * self.frames_per_output * self.output_rate;
        if wanted.end - wanted.start < shortest {
            return;
        }
        self.looping = Some(wanted);
        self.last_loop = Some(wanted);
        if self.position >= wanted.end {
            let length = wanted.end - wanted.start;
            let into = (self.position - wanted.start).rem_euclid(length);
            self.jump(wanted.start + into);
        }
    }

    /// Works out this block's rate from the hand, the other deck or the tempo fader.
    fn steer(&mut self, lead: Option<Lead>, frames: usize) {
        let block_seconds = frames as f64 / self.output_rate;
        if self.touched {
            let track_frames = self.output_rate * self.frames_per_output;
            let wanted = (self.touch_target - self.position) / (TOUCH_TAU_SECONDS * track_frames);
            let follow = 1.0 - (-block_seconds / (TOUCH_TAU_SECONDS / 3.0)).exp();
            let wanted = wanted.clamp(-TOUCH_MOST_RATE, TOUCH_MOST_RATE);
            self.rate += (wanted - self.rate) * follow;
            return;
        }
        // Taken for the moment so the deck can be moved by what the grid says.
        let grid = self.grid.take();
        let wanted = match (lead.filter(|_| self.sync), &grid) {
            (Some(lead), Some(grid)) => self.follow(lead, grid, block_seconds),
            _ => {
                self.locked = false;
                self.tempo * (1.0 + self.nudge)
            }
        };
        self.grid = grid;
        // Coming off a hand or a stop the platter takes a moment; a tempo change is immediate.
        self.rate = if (wanted - self.rate).abs() > 0.2 {
            let pick_up = 1.0 - (-block_seconds / RELEASE_TAU_SECONDS).exp();
            self.rate + (wanted - self.rate) * pick_up
        } else {
            wanted
        };
    }

    fn follow(&mut self, lead: Lead, grid: &BeatMap, block_seconds: f64) -> f64 {
        let period = grid.period_at(self.position);
        let own_bpm = 60.0 * self.frames_per_output * self.output_rate / period;
        let multiple = beat_multiple(lead.bpm, own_bpm);
        let matched = lead.speed * multiple * period / self.frames_per_output;
        self.sync_offset += self.nudge * lead.speed * multiple * block_seconds * self.output_rate;
        let beat = grid.beat_at(self.position);
        let gap = phase_gap(lead.beat * multiple + self.sync_offset, beat);
        if !self.locked {
            self.locked = true;
            if gap.abs() > SYNC_JUMP_BEATS {
                let to = grid.position_of(beat + gap);
                self.jump(to);
                self.locked = true;
                return matched;
            }
        }
        let gap_seconds = gap * period / (self.frames_per_output * self.output_rate);
        let correction =
            (gap_seconds / SYNC_GLIDE_SECONDS).clamp(-SYNC_MOST_CORRECTION, SYNC_MOST_CORRECTION);
        matched * (1.0 + correction)
    }

    /// Fills `out`, at most [`BLOCK`] frames, and returns how many had audio behind them.
    pub fn render(&mut self, kernel: &Kernel, out: &mut [Frame], lead: Option<Lead>) -> usize {
        // Taken for the block so the rest of the deck can be borrowed; put back below.
        let Some(audio) = self.audio.take() else {
            out.fill([0.0; 2]);
            return out.len();
        };
        let ready = audio.ready_frames();
        let moving = self.playing || self.touched;
        if moving {
            self.steer(lead, out.len());
        }
        let step = self.reading_step();
        let advance = self.frames_per_output * self.rate;
        let mut heard = 0;
        for frame in out.iter_mut() {
            let mut sample = [0.0; 2];
            if moving {
                if let Some(active) = self.looping
                    && advance > 0.0
                    && self.position >= active.end
                    && self.position - advance < active.end
                {
                    let length = active.end - active.start;
                    self.fade_from_here(JUMP_FADE_FRAMES);
                    self.position -= length;
                    self.read_at -= length;
                    self.locked = false;
                }
                sample = kernel.read(&audio, self.read_at, ready);
                if self.read_at < ready as f64 {
                    heard += 1;
                }
                self.read_at += step;
                self.position += advance;
                if let Some(there) = &mut self.slip {
                    *there += advance;
                }
            } else {
                heard += 1;
            }
            *frame = self.faded(kernel, &audio, ready, sample);
        }
        if self.playing {
            self.running_for += out.len() as u64;
            if self.keylocked() {
                self.join(&audio, ready);
            }
            let ended = audio.is_finished() && self.position >= ready as f64;
            if ended && !self.touched {
                self.playing = false;
                self.fade = None;
                heard = out.len();
            }
        }
        if self.position < 0.0 && !self.playing && !self.touched {
            self.position = 0.0;
            self.read_at = 0.0;
        }
        self.audio = Some(audio);
        heard
    }

    fn faded(&mut self, kernel: &Kernel, audio: &TrackAudio, ready: u64, sample: Frame) -> Frame {
        let Some(fade) = &mut self.fade else {
            return sample;
        };
        let along = (fade.at as f32 + 0.5) / fade.length as f32;
        let (fall, rise) = if fade.aligned {
            let rise = 0.5 - 0.5 * (std::f32::consts::PI * along).cos();
            (1.0 - rise, rise)
        } else {
            let (rise, fall) = (std::f32::consts::FRAC_PI_2 * along).sin_cos();
            (fall, rise)
        };
        let mut output = sample.map(|level| level * rise);
        if let Some((at, step)) = &mut fade.from {
            let old = kernel.read(audio, *at, ready);
            *at += *step;
            output[0] += old[0] * fall;
            output[1] += old[1] * fall;
        }
        fade.at += 1;
        if fade.at >= fade.length {
            self.fade = None;
        }
        output
    }

    /// Brings the sound back to where the deck is, if it has drifted and this is a good moment.
    fn join(&mut self, audio: &TrackAudio, ready: u64) {
        if self.fade.is_some() {
            return;
        }
        let track_rate = self.frames_per_output * self.output_rate;
        let drift = (self.position - self.read_at).abs() / track_rate;
        if drift < 1e-7 {
            return;
        }
        let fade_seconds = f64::from(JOIN_FADE_FRAMES) / self.output_rate;
        let before_beat = self.grid.as_ref().map(|grid| {
            let beat = grid.beat_at(self.position);
            let period = grid.period_at(self.position) / track_rate;
            // Half beats matter as much as beats once there are hats on them.
            let to_next = ((beat * 2.0).floor() + 1.0) / 2.0 - beat;
            (to_next * period / self.rate.max(0.1), beat)
        });
        let good_moment = before_beat.is_none_or(|(seconds, _)| {
            seconds > fade_seconds * 1.1 && seconds < fade_seconds * 1.1 + 0.03
        });
        if !(drift > JOIN_NEEDED || (drift > JOIN_WANTED && good_moment)) {
            return;
        }
        let to = best_join(audio, ready, self.read_at, self.position, track_rate);
        self.fade = Some(Fade {
            from: Some((self.read_at, self.frames_per_output)),
            at: 0,
            length: JOIN_FADE_FRAMES,
            aligned: true,
        });
        self.read_at = to;
    }
}

fn mono(audio: &TrackAudio, index: i64, ready: u64) -> f32 {
    let [left, right] = audio.frame(index, ready);
    left + right
}

/// The place near `wanted` whose sound carries on best from `reading`. A coarse search on every
/// fourth sample finds the area, then a fine one settles it to the sample.
fn best_join(audio: &TrackAudio, ready: u64, reading: f64, wanted: f64, track_rate: f64) -> f64 {
    let from = reading.round() as i64;
    let centre = wanted.round() as i64;
    let reach = (JOIN_SEARCH * track_rate) as i64;
    let mut template = [0.0f32; JOIN_POINTS];
    for (point, value) in template.iter_mut().enumerate() {
        *value = mono(audio, from + (point * JOIN_STEP) as i64, ready);
    }
    let template_energy: f32 = template.iter().map(|value| value * value).sum();
    if template_energy < 1e-6 {
        return wanted;
    }
    const MOST_LAGS: usize = 1_024;
    let lags = ((2 * reach) as usize / JOIN_STEP).min(MOST_LAGS - JOIN_POINTS);
    let mut nearby = [0.0f32; MOST_LAGS];
    let first = centre - (lags * JOIN_STEP / 2) as i64;
    let points = lags + JOIN_POINTS;
    for (point, value) in nearby[..points].iter_mut().enumerate() {
        *value = mono(audio, first + (point * JOIN_STEP) as i64, ready);
    }
    let score = |samples: &[f32], offset: i64| {
        let mut product = 0.0f32;
        let mut energy = 0.0f32;
        for (a, b) in template.iter().zip(samples) {
            product += a * b;
            energy += b * b;
        }
        // Nearer the right place is worth a slightly rougher join.
        let away = offset as f32 / reach.max(1) as f32;
        product / (template_energy * energy + 1e-9).sqrt() - 0.12 * away * away
    };
    let mut best = (f32::MIN, centre);
    for lag in 0..lags {
        let at = first + (lag * JOIN_STEP) as i64;
        let found = score(&nearby[lag..lag + JOIN_POINTS], at - centre);
        if found > best.0 {
            best = (found, at);
        }
    }
    let coarse = best.1;
    best.0 = f32::MIN;
    for at in coarse - JOIN_STEP as i64 + 1..coarse + JOIN_STEP as i64 {
        let mut samples = [0.0f32; JOIN_POINTS];
        for (point, value) in samples.iter_mut().enumerate() {
            *value = mono(audio, at + (point * JOIN_STEP) as i64, ready);
        }
        let found = score(&samples, at - centre);
        if found > best.0 {
            best = (found, at);
        }
    }
    best.1 as f64 + (reading - reading.round())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(frequency: f64, seconds: f64) -> Vec<f32> {
        (0..(seconds * f64::from(RATE)) as usize)
            .flat_map(|frame| {
                let angle = std::f64::consts::TAU * frequency * frame as f64 / f64::from(RATE);
                [angle.sin() as f32 * 0.5; 2]
            })
            .collect()
    }

    /// A click on every beat at `bpm`.
    fn clicks(bpm: f64, beats: usize) -> (Vec<f32>, BeatMap) {
        let period = 60.0 / bpm * f64::from(RATE);
        let mut stereo = vec![0.0; ((beats as f64 + 1.0) * period) as usize * 2];
        let mut places = Vec::new();
        for beat in 0..beats {
            let at = beat as f64 * period;
            places.push(at);
            let start = at.ceil() as usize;
            for offset in 0..200 {
                let level = (1.0 - offset as f32 / 200.0) * (offset as f32 * 0.4).cos() * 0.8;
                stereo[2 * (start + offset)] = level;
                stereo[2 * (start + offset) + 1] = level;
            }
        }
        (stereo, BeatMap::new(places, 0).unwrap())
    }

    fn deck(stereo: &[f32], grid: Option<BeatMap>) -> Playhead {
        let mut deck = Playhead::new(RATE);
        deck.load(TrackAudio::of(stereo, RATE), grid.map(Arc::new), 0.0);
        deck
    }

    fn render(deck: &mut Playhead, frames: usize) -> Vec<f32> {
        let kernel = Kernel::new();
        let mut left = Vec::with_capacity(frames);
        let mut block = [[0.0; 2]; BLOCK];
        while left.len() < frames {
            let count = BLOCK.min(frames - left.len());
            deck.render(&kernel, &mut block[..count], None);
            left.extend(block[..count].iter().map(|frame| frame[0]));
        }
        left
    }

    fn onsets(samples: &[f32]) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        for (index, sample) in samples.iter().enumerate() {
            if sample.abs() > 0.3 && found.last().is_none_or(|last| index - last > 4_000) {
                found.push(index);
            }
        }
        found
    }

    fn frequency(samples: &[f32]) -> f64 {
        let crossings: Vec<f64> = samples
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0] <= 0.0 && pair[1] > 0.0)
            .map(|(index, pair)| index as f64 + f64::from(-pair[0] / (pair[1] - pair[0])))
            .collect();
        let periods = crossings.len() - 1;
        periods as f64 * f64::from(RATE) / (crossings[periods] - crossings[0])
    }

    #[test]
    fn at_its_own_tempo_a_deck_plays_the_recording_untouched() {
        let track = sine(440.0, 1.0);
        let mut deck = deck(&track, None);
        deck.act(Move::Play(true));
        let heard = render(&mut deck, 10_000);
        for index in 100..10_000 {
            assert!((heard[index] - track[2 * index]).abs() < 1e-4);
        }
    }

    #[test]
    fn with_keylock_off_the_pitch_follows_the_tempo() {
        let mut deck = deck(&sine(1_000.0, 3.0), None);
        deck.act(Move::Keylock(false));
        deck.act(Move::Tempo(1.06));
        deck.act(Move::Play(true));
        let heard = render(&mut deck, 48_000);
        assert!((frequency(&heard[1_000..]) - 1_060.0).abs() < 0.5);
        assert!((deck.seconds() - 1.06).abs() < 1e-3);
    }

    #[test]
    fn with_keylock_on_the_pitch_and_level_hold_while_the_tempo_moves() {
        for tone in [55.0, 440.0, 3_000.0] {
            for tempo in [0.94, 1.06] {
                let mut deck = deck(&sine(tone, 4.0), None);
                deck.act(Move::Tempo(tempo));
                deck.act(Move::Play(true));
                let heard = render(&mut deck, 96_000);
                let cents = 1_200.0 * (frequency(&heard[2_000..]) / tone).log2();
                assert!(cents.abs() < 3.0, "{tone} Hz at {tempo}: {cents} cents");
                assert!((deck.seconds() - 2.0 * tempo).abs() < 0.015);
                let dip = heard[2_000..]
                    .chunks(1_920)
                    .map(|chunk| {
                        chunk
                            .iter()
                            .fold(0.0f32, |most, value| most.max(value.abs()))
                    })
                    .fold(1.0f32, f32::min);
                assert!(dip > 0.44, "{tone} Hz at {tempo} dips to {dip}");
            }
        }
    }

    #[test]
    fn keylock_brings_every_beat_in_on_time() {
        let (track, grid) = clicks(126.0, 60);
        let mut deck = deck(&track, Some(grid));
        deck.act(Move::Tempo(1.04));
        deck.act(Move::Play(true));
        let heard = render(&mut deck, 48_000 * 20);
        let period = 60.0 / (126.0 * 1.04) * f64::from(RATE);
        let found = onsets(&heard);
        assert!(found.len() > 40);
        for (beat, onset) in found.iter().enumerate() {
            let late_ms = (*onset as f64 - beat as f64 * period) / 48.0;
            assert!(late_ms.abs() < 6.0, "beat {beat} is {late_ms} ms out");
        }
    }

    #[test]
    fn a_loop_repeats_to_the_sample() {
        let (track, grid) = clicks(120.0, 40);
        let mut deck = deck(&track, Some(grid));
        deck.act(Move::Play(true));
        deck.act(Move::LoopBeats(4.0));
        let heard = render(&mut deck, 48_000 * 10);
        let found = onsets(&heard);
        assert_eq!(found.len(), 20);
        // The first is heard through the fade that starts the deck.
        for pair in found[1..].windows(2) {
            assert!((pair[1] - pair[0]).abs_diff(24_000) <= 1);
        }
        assert!(deck.seconds() <= 2.0);
        deck.act(Move::LoopToggle);
        render(&mut deck, 48_000 * 3);
        assert!(deck.seconds() > 2.0);
    }

    #[test]
    fn a_synced_deck_takes_the_others_tempo_and_beat() {
        let (track, grid) = clicks(126.0, 80);
        let (other, other_grid) = clicks(122.0, 80);
        let mut leader = deck(&track, Some(grid));
        let mut follower = deck(&other, Some(other_grid));
        leader.act(Move::Play(true));
        let kernel = Kernel::new();
        let mut block = [[0.0; 2]; BLOCK];
        for _ in 0..200 {
            leader.render(&kernel, &mut block, None);
        }
        follower.act(Move::Sync(true));
        follower.act(Move::Play(true));
        for _ in 0..5_000 {
            let lead = leader.lead();
            follower.render(&kernel, &mut block, lead);
            leader.render(&kernel, &mut block, None);
        }
        let gap = phase_gap(leader.beat().unwrap(), follower.beat().unwrap());
        assert!(gap.abs() < 0.002, "{gap} beats apart");
        assert!((follower.rate() - 126.0 / 122.0).abs() < 1e-3);
    }

    #[test]
    fn a_cue_jump_keeps_the_beat() {
        let (track, grid) = clicks(120.0, 60);
        let mut deck = deck(&track, Some(grid));
        deck.act(Move::Play(true));
        render(&mut deck, 26_000);
        let before = deck.beat().unwrap();
        deck.act(Move::Seek {
            to: 24_000.0 * 16.0,
            keep_beat: true,
        });
        let after = deck.beat().unwrap();
        assert!((after - 16.0 - (before - before.round())).abs() < 1e-6);
    }

    #[test]
    fn the_cue_button_plays_while_held_and_comes_back() {
        let mut deck = deck(&sine(200.0, 2.0), None);
        deck.act(Move::CuePress { snap: false });
        assert!(deck.playing);
        render(&mut deck, 4_800);
        assert!(deck.seconds() > 0.09);
        deck.act(Move::CueRelease);
        assert!(!deck.playing);
        assert_eq!(deck.seconds(), 0.0);
    }

    #[test]
    fn slip_comes_back_to_where_the_track_would_have_been() {
        let (track, grid) = clicks(120.0, 60);
        let mut deck = deck(&track, Some(grid));
        deck.act(Move::Play(true));
        render(&mut deck, 48_000);
        deck.act(Move::Slip(true));
        deck.act(Move::LoopBeats(0.5));
        render(&mut deck, 48_000);
        assert!(deck.seconds() < 1.3);
        deck.act(Move::Slip(false));
        assert!((deck.seconds() - 2.0).abs() < 1e-3);
    }

    #[test]
    fn a_hand_on_the_platter_moves_the_record_both_ways() {
        let mut deck = deck(&sine(200.0, 4.0), None);
        deck.act(Move::Play(true));
        render(&mut deck, 48_000);
        deck.act(Move::Touch(true));
        deck.act(Move::Drag(-9_600.0));
        render(&mut deck, 9_600);
        assert!((deck.seconds() - 0.8).abs() < 0.02, "{}", deck.seconds());
        deck.act(Move::Touch(false));
        render(&mut deck, 48_000);
        assert!((deck.seconds() - 1.8).abs() < 0.1);
    }

    #[test]
    fn a_deck_stops_at_the_end_of_its_track() {
        let mut deck = deck(&sine(200.0, 0.2), None);
        deck.act(Move::Play(true));
        render(&mut deck, 12_000);
        assert!(!deck.playing);
    }
}

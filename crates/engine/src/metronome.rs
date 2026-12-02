//! The grid editor's metronome: a click on every beat of the previewed track's grid, a higher
//! one on each downbeat, placed to the sample in the preview channel.
//!
//! Both clicks are made once per output rate into fixed arrays, and the beats arrive as one
//! boxed list made off the audio thread, so playing them allocates nothing.

use std::f32::consts::TAU;

use resonance_core::beat_grid::BEATS_PER_BAR;

const DOWNBEAT_HZ: f32 = 1_600.0;
const DOWNBEAT_SECONDS: f32 = 0.012;
const BEAT_HZ: f32 = 1_000.0;
const BEAT_SECONDS: f32 = 0.010;
/// The click's level before the preview volume, loud enough to hear over a mastered track.
const CLICK_GAIN: f32 = 0.5;
/// Time constants per click length: the envelope is down 43 dB by the end, so it stops cleanly.
const DECAY_CONSTANTS: f32 = 5.0;
/// The longest click at the highest output rate the engine expects.
const MOST_CLICK_FRAMES: usize = 2_304;
const HIGHEST_RATE: u32 = 192_000;

/// The beats to click on, in seconds of the previewed file.
pub(crate) struct MetronomeBeats {
    pub beats_s: Box<[f64]>,
    pub first_downbeat: u32,
}

/// One click, as mono samples.
struct Click {
    samples: [f32; MOST_CLICK_FRAMES],
    frames: usize,
}

impl Click {
    fn new(hz: f32, seconds: f32, rate: u32) -> Self {
        let rate = rate.clamp(1, HIGHEST_RATE) as f32;
        let frames = ((seconds * rate) as usize).min(MOST_CLICK_FRAMES);
        let mut samples = [0.0; MOST_CLICK_FRAMES];
        let tau = seconds / DECAY_CONSTANTS;
        for (n, sample) in samples.iter_mut().take(frames).enumerate() {
            let t = n as f32 / rate;
            // A sine from zero phase starts at zero, so the click has no step at its front.
            *sample = (TAU * hz * t).sin() * (-t / tau).exp();
        }
        Self { samples, frames }
    }
}

pub(crate) struct Metronome {
    downbeat: Click,
    beat: Click,
    rate: f64,
    beats: Option<MetronomeBeats>,
    /// The next beat to click, an index into the beats.
    next: usize,
    /// The frame the last render ended on, to notice a seek.
    resume_frame: u64,
    /// The click sounding and how far into it, if one is.
    sounding: Option<(bool, usize)>,
}

impl Metronome {
    pub fn new(rate: u32) -> Self {
        Self {
            downbeat: Click::new(DOWNBEAT_HZ, DOWNBEAT_SECONDS, rate),
            beat: Click::new(BEAT_HZ, BEAT_SECONDS, rate),
            rate: f64::from(rate.max(1)),
            beats: None,
            next: 0,
            resume_frame: u64::MAX,
            sounding: None,
        }
    }

    /// Remakes the clicks for a new output rate, keeping the beats.
    pub fn set_rate(&mut self, rate: u32) {
        self.downbeat = Click::new(DOWNBEAT_HZ, DOWNBEAT_SECONDS, rate);
        self.beat = Click::new(BEAT_HZ, BEAT_SECONDS, rate);
        self.rate = f64::from(rate.max(1));
        self.resume_frame = u64::MAX;
        self.sounding = None;
    }

    /// Swaps in a new list of beats, or none, and hands back the old one to be freed elsewhere.
    pub fn replace(&mut self, beats: Option<MetronomeBeats>) -> Option<MetronomeBeats> {
        self.resume_frame = u64::MAX;
        self.sounding = None;
        std::mem::replace(&mut self.beats, beats)
    }

    fn frame_of(&self, seconds: f64) -> u64 {
        (seconds.max(0.0) * self.rate).round() as u64
    }

    /// Adds the clicks for `frames` output frames that start at `from_frame` of the file.
    pub fn render(
        &mut self,
        out: &mut [f32],
        channels: usize,
        from_frame: u64,
        frames: usize,
        gain: f32,
    ) {
        let Some(beats) = self.beats.as_ref() else {
            return;
        };
        if from_frame != self.resume_frame {
            let rate = self.rate;
            self.next = beats
                .beats_s
                .partition_point(|beat| ((beat.max(0.0) * rate).round() as u64) < from_frame);
            self.sounding = None;
        }
        let first_downbeat = beats.first_downbeat as usize;
        let mut next_frame = beats
            .beats_s
            .get(self.next)
            .map(|beat| self.frame_of(*beat));
        for (index, frame) in out.chunks_mut(channels).take(frames).enumerate() {
            let at = from_frame + index as u64;
            if next_frame.is_some_and(|beat| beat <= at) {
                let downbeat = (self.next + BEATS_PER_BAR - first_downbeat % BEATS_PER_BAR)
                    .is_multiple_of(BEATS_PER_BAR);
                self.sounding = Some((downbeat, 0));
                self.next += 1;
                next_frame = beats
                    .beats_s
                    .get(self.next)
                    .map(|beat| self.frame_of(*beat));
            }
            if let Some((downbeat, position)) = self.sounding {
                let click = if downbeat { &self.downbeat } else { &self.beat };
                let sample = click.samples[position] * CLICK_GAIN * gain;
                for channel in frame.iter_mut().take(2) {
                    *channel += sample;
                }
                self.sounding = (position + 1 < click.frames).then_some((downbeat, position + 1));
            }
        }
        self.resume_frame = from_frame + frames as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn beats(beats_s: &[f64], first_downbeat: u32) -> Option<MetronomeBeats> {
        Some(MetronomeBeats {
            beats_s: beats_s.to_vec().into_boxed_slice(),
            first_downbeat,
        })
    }

    fn first_sound(out: &[f32]) -> Option<usize> {
        out.chunks(2).position(|frame| frame[0] != 0.0)
    }

    #[test]
    fn a_click_starts_on_the_beats_sample_and_downbeats_are_higher() {
        let mut metronome = Metronome::new(RATE);
        // Beat 0 is beat 4 of the pickup; beat 1 is a downbeat.
        metronome.replace(beats(&[0.01, 0.51], 1));
        let mut out = vec![0.0; 2 * RATE as usize];
        metronome.render(&mut out, 2, 0, RATE as usize, 1.0);
        let first = 480;
        // A sine from zero phase is silent on its first sample.
        assert_eq!(first_sound(&out), Some(first + 1));
        let second = (0.51 * f64::from(RATE)).round() as usize;
        assert!(out[2 * (second - 1)..2 * second].iter().all(|s| *s == 0.0));
        assert!(out[2 * (second + 1)] != 0.0);
        // Count upward zero crossings in each click's first 10 ms to read its pitch.
        let crossings = |start: usize| {
            out[2 * start..2 * (start + 480)]
                .chunks(2)
                .map(|frame| frame[0])
                .collect::<Vec<_>>()
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count()
        };
        assert_eq!(crossings(first), 10);
        assert_eq!(crossings(second), 16);
        // The 12 ms click has stopped by 13 ms.
        let after = second + (0.013 * f64::from(RATE)) as usize;
        assert!(out[2 * after..].iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_click_carries_over_a_buffer_boundary_and_a_seek_finds_its_place() {
        let mut metronome = Metronome::new(RATE);
        metronome.replace(beats(&[0.0, 0.5, 1.0], 0));
        let mut whole = vec![0.0; 2 * 1_000];
        metronome.render(&mut whole, 2, 23_900, 1_000, 1.0);
        metronome.replace(beats(&[0.0, 0.5, 1.0], 0));
        let mut first = vec![0.0; 2 * 300];
        let mut second = vec![0.0; 2 * 700];
        metronome.render(&mut first, 2, 23_900, 300, 1.0);
        metronome.render(&mut second, 2, 24_200, 700, 1.0);
        first.extend(second);
        assert_eq!(first, whole);

        // Seeking back clicks again from the right beat.
        let mut sought = vec![0.0; 2 * 200];
        metronome.render(&mut sought, 2, 23_950, 200, 1.0);
        assert_eq!(first_sound(&sought), Some(51));
    }

    #[test]
    fn no_beats_and_no_gain_are_silent() {
        let mut metronome = Metronome::new(RATE);
        let mut out = vec![0.0; 2 * 1_000];
        metronome.render(&mut out, 2, 0, 1_000, 1.0);
        metronome.replace(beats(&[0.001], 0));
        metronome.render(&mut out, 2, 0, 1_000, 0.0);
        assert!(out.iter().all(|s| *s == 0.0));
    }
}

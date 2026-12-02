//! Vocal presence from the harmonic part of the mid channel, `(L + R) / 2`, between 250 Hz and
//! 4 kHz, without stems or a model.
//!
//! Three things set a voice apart. It holds a pitch from 110 to 880 Hz for longer than a drum
//! hit, so a harmonic series stays continuous for more than 120 ms. Its pitch wavers: sung notes
//! carry vibrato at 4.5 to 7.5 Hz, where a synth lead holds still. And its energy sits in the
//! formant region, 500 Hz to 3.5 kHz, rather than under 200 Hz.

use crate::frontend::{FRAMES_PER_SECOND, SPECTRUM_BINS};
use crate::key::{bin_at, bin_hz, vertex_offset};

const F0_HZ: (f64, f64) = (110.0, 880.0);
/// Harmonics counted towards a pitch candidate. The bass and the cymbals sit outside.
const BAND_HZ: (f64, f64) = (250.0, 4_000.0);
const CANDIDATE_STEP_CENTS: f64 = 12.5;
const MAX_HARMONIC: usize = 12;
/// Each higher harmonic counts this much less, so a candidate an octave down cannot win on the
/// same peaks.
const HARMONIC_DECAY: f32 = 0.9;
/// The share of the band's power that the candidate's harmonics must carry.
const MIN_HARMONICITY: f64 = 0.5;
/// A frame quieter than this in the band is not voiced: the summed squared magnitudes of a
/// -60 dBFS sine.
const MIN_BAND_POWER: f64 = 0.08;
/// A pitch must hold this long to count as sung rather than struck.
const MIN_RUN_S: f64 = 0.12;
/// Neighbouring frames further apart than a semitone start a new note.
const MAX_STEP_CENTS: f32 = 100.0;
const VIBRATO_HZ: (f64, f64) = (4.5, 7.5);
/// Vibrato this deep, in cents either side of the note, counts fully.
const FULL_VIBRATO_CENTS: f64 = 25.0;
/// Frames in one stretch of a note checked for vibrato: 0.74 s, over three cycles at 4.5 Hz.
const VIBRATO_FRAMES: usize = 64;
/// A stretch shorter than this, two cycles at 4.5 Hz, is too short to show vibrato.
const MIN_VIBRATO_FRAMES: usize = 38;
const FORMANT_HZ: (f64, f64) = (500.0, 3_500.0);
const LOW_HZ: f64 = 200.0;

/// What one frame says about a voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VocalFrame {
    /// The pitch in cents from A4, or `None` when the frame holds no clear harmonic series.
    pub cents: Option<f32>,
    /// Power from 500 Hz to 3.5 kHz over power under 200 Hz, in decibels.
    pub formant_db: f32,
}

fn magnitude_at(spectrum: &[f32], hz: f64) -> f32 {
    let position = hz / bin_hz();
    let below = position.floor() as usize;
    let Some(&low) = spectrum.get(below) else {
        return 0.0;
    };
    let high = spectrum.get(below + 1).copied().unwrap_or(0.0);
    low + (high - low) * (position - below as f64) as f32
}

fn band_power(spectrum: &[f32], (low, high): (f64, f64)) -> f64 {
    let range = bin_at(low).max(1)..=bin_at(high).min(SPECTRUM_BINS - 1);
    spectrum[range]
        .iter()
        .map(|value| f64::from(*value).powi(2))
        .sum()
}

/// The harmonic numbers of `f0` that fall in the band, with their frequencies.
fn harmonics(f0: f64) -> impl Iterator<Item = (usize, f64)> {
    (1..=MAX_HARMONIC)
        .map(move |number| (number, f0 * number as f64))
        .filter(|(_, hz)| (BAND_HZ.0..=BAND_HZ.1).contains(hz))
}

/// Picks the pitch whose harmonics carry the most of the frame by subharmonic summation, then
/// refines it from the interpolated peaks of those harmonics.
pub(crate) fn analyse_frame(spectrum: &[f32]) -> VocalFrame {
    let formant = band_power(spectrum, FORMANT_HZ);
    let low = band_power(spectrum, (0.0, LOW_HZ));
    let unvoiced = VocalFrame {
        cents: None,
        formant_db: (10.0 * ((formant + 1e-9) / (low + 1e-9)).log10()) as f32,
    };
    let total = band_power(spectrum, BAND_HZ);
    if total < MIN_BAND_POWER {
        return unvoiced;
    }
    let candidates = (1_200.0 * (F0_HZ.1 / F0_HZ.0).log2() / CANDIDATE_STEP_CENTS) as usize;
    let mut best = (0.0f32, F0_HZ.0);
    for step in 0..=candidates {
        let f0 = F0_HZ.0 * 2f64.powf(step as f64 * CANDIDATE_STEP_CENTS / 1_200.0);
        let salience = harmonics(f0)
            .map(|(number, hz)| HARMONIC_DECAY.powi(number as i32 - 1) * magnitude_at(spectrum, hz))
            .sum::<f32>();
        if salience > best.0 {
            best = (salience, f0);
        }
    }
    let (mut weighted, mut weight, mut series, mut peaks) = (0.0, 0.0, 0.0, 0);
    for (number, hz) in harmonics(best.1) {
        let centre = bin_at(hz).clamp(2, SPECTRUM_BINS - 3);
        let bin = (centre - 1..=centre + 1)
            .max_by(|a, b| spectrum[*a].total_cmp(&spectrum[*b]))
            .unwrap_or(centre);
        let (before, here, after) = (spectrum[bin - 1], spectrum[bin], spectrum[bin + 1]);
        if here <= before || here < after || here <= 0.0 {
            continue;
        }
        let peak_hz = (bin as f64 + vertex_offset(before, here, after)) * bin_hz();
        weighted += f64::from(here) * peak_hz / number as f64;
        weight += f64::from(here);
        series += [before, here, after]
            .iter()
            .map(|value| f64::from(*value).powi(2))
            .sum::<f64>();
        peaks += 1;
    }
    if peaks < 2 || series / total < MIN_HARMONICITY {
        return unvoiced;
    }
    VocalFrame {
        cents: Some((1_200.0 * (weighted / weight / 440.0).log2()) as f32),
        ..unvoiced
    }
}

/// How far the pitch wavers at vibrato rates, in cents either side of the note. A straight line
/// is fitted and taken off first, so a slide between notes does not count.
fn vibrato_cents(cents: &[f32]) -> f64 {
    let n = cents.len() as f64;
    let mean_x = (n - 1.0) / 2.0;
    let mean_y = cents.iter().map(|value| f64::from(*value)).sum::<f64>() / n;
    let (mut cross, mut spread) = (0.0, 0.0);
    for (x, y) in cents.iter().enumerate() {
        cross += (x as f64 - mean_x) * (f64::from(*y) - mean_y);
        spread += (x as f64 - mean_x).powi(2);
    }
    let slope = if spread > 0.0 { cross / spread } else { 0.0 };
    let window: Vec<f64> = (0..cents.len())
        .map(|x| 0.5 - 0.5 * (std::f64::consts::TAU * (x as f64 + 0.5) / n).cos())
        .collect();
    let window_sum = window.iter().sum::<f64>();
    let mut deepest = 0.0f64;
    let mut hz = VIBRATO_HZ.0;
    while hz <= VIBRATO_HZ.1 {
        let step = std::f64::consts::TAU * hz / FRAMES_PER_SECOND;
        let (mut re, mut im) = (0.0, 0.0);
        for (x, (value, weight)) in cents.iter().zip(&window).enumerate() {
            let detrended = f64::from(*value) - mean_y - slope * (x as f64 - mean_x);
            re += weight * detrended * (step * x as f64).cos();
            im -= weight * detrended * (step * x as f64).sin();
        }
        deepest = deepest.max(2.0 * re.hypot(im) / window_sum);
        hz += 0.25;
    }
    deepest
}

/// Vocal activity per frame, from 0 to 1. Frames outside a held pitch score 0. Inside one, a
/// steady pitch scores 0.4 and full vibrato 1, scaled down by up to half when the formant
/// region is quieter than the low end.
pub(crate) fn activity(frames: &[VocalFrame]) -> Vec<f32> {
    let mut out = vec![0.0f32; frames.len()];
    let min_run = (MIN_RUN_S * FRAMES_PER_SECOND).ceil() as usize;
    let mut start = 0;
    while start < frames.len() {
        let Some(first) = frames[start].cents else {
            start += 1;
            continue;
        };
        let mut pitches = vec![first];
        let mut end = start + 1;
        while let Some(Some(next)) = frames.get(end).map(|frame| frame.cents) {
            if (next - pitches[pitches.len() - 1]).abs() > MAX_STEP_CENTS {
                break;
            }
            pitches.push(next);
            end += 1;
        }
        if pitches.len() >= min_run {
            score_note(&pitches, &frames[start..end], &mut out[start..end]);
        }
        start = end;
    }
    out
}

fn score_note(pitches: &[f32], frames: &[VocalFrame], out: &mut [f32]) {
    let mut offset = 0;
    while offset < pitches.len() {
        let rest = pitches.len() - offset;
        let length = if rest < VIBRATO_FRAMES + MIN_VIBRATO_FRAMES {
            rest
        } else {
            VIBRATO_FRAMES
        };
        let stretch = offset..offset + length;
        let vibrato = if length >= MIN_VIBRATO_FRAMES {
            (vibrato_cents(&pitches[stretch.clone()]) / FULL_VIBRATO_CENTS).min(1.0)
        } else {
            0.0
        };
        for (frame, score) in frames[stretch.clone()].iter().zip(&mut out[stretch]) {
            let formant = ((f64::from(frame.formant_db) + 6.0) / 18.0).clamp(0.0, 1.0);
            *score = ((0.4 + 0.6 * vibrato) * (0.5 + 0.5 * formant)) as f32;
        }
        offset += length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vibrato_depth_is_read_in_cents_either_side() {
        let wobble: Vec<f32> = (0..VIBRATO_FRAMES)
            .map(|x| {
                let t = x as f64 / FRAMES_PER_SECOND;
                (300.0 + 50.0 * t + 30.0 * (std::f64::consts::TAU * 5.5 * t).sin()) as f32
            })
            .collect();
        let depth = vibrato_cents(&wobble);
        assert!((depth - 30.0).abs() < 4.0, "{depth}");
        let slide: Vec<f32> = (0..VIBRATO_FRAMES).map(|x| x as f32 * 2.0).collect();
        assert!(vibrato_cents(&slide) < 1.0);
    }
}

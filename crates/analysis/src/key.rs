//! Tuning offset and key, read from the harmonic part of the front end.
//!
//! The tuning offset follows Harte and Sandler ("Automatic chord identification using a
//! quantised chromagram", AES 2005): every spectral peak's distance from the nearest equal-tempered
//! semitone is a point on a circle 100 cents round, and the weighted circular mean of those points
//! is how far the whole track sits from A4 = 440 Hz. Vinyl rips, analogue masters and records
//! played off pitch land anywhere in -50 to +50 cents.
//!
//! The chroma is built from the same peaks, moved by that offset first, so a track 32 cents flat
//! fills the right pitch classes instead of smearing across two. Only stretches where the
//! harmonic part carries at least a quarter of the energy count, so a drum intro's stray peaks
//! do not pull the key.
//!
//! The profiles are shaped for club music, where minor keys use the natural minor: the flat
//! seventh is strong and the raised seventh of the classical harmonic minor is rare (Faraldo et
//! al., "Key estimation in electronic dance music", ECIR 2016). Classical profiles that lean on
//! the raised seventh read many minor club tracks as their relative major.

use resonance_core::analysis::KeyReading;
use resonance_core::harmony::{Chroma, PITCH_CLASSES};
use resonance_core::key::{Key, Mode};

use crate::frontend::{
    FFT_SIZE, FRAMES_PER_SECOND, FrontEnd, SAMPLE_RATE, SPECTRUM_BINS, SeparatedFrame,
};
use crate::{Analyser, AnalyserTier, AnalysisError};

/// Peaks between these frequencies set the tuning offset.
const TUNING_HZ: (f64, f64) = (100.0, 2_000.0);
/// Peaks between these frequencies fill the chroma. Below 200 Hz bass notes are too close
/// together for the spectrum to tell apart.
const CHROMA_HZ: (f64, f64) = (200.0, 5_000.0);
/// Peaks quieter than this share of the frame's loudest peak are ignored.
const PEAK_FLOOR: f32 = 0.01;
/// Stretches with a smaller harmonic share are drums and do not count towards the key. The share
/// is taken over the chroma's band, since a kick's sustained low end separates as harmonic but
/// carries no key.
pub const MIN_HARMONIC_RATIO: f64 = 0.25;
/// The stretch length used when no beat grid is given.
const DEFAULT_SEGMENT_S: f64 = 2.0;
const HANN_PEAK_POWER: f64 = 0.2308;
/// A lead over the runner-up this large counts as certain.
const CERTAIN_MARGIN: f64 = 0.1;

/// Weights for each scale degree above the tonic, from the unison to the major seventh.
const MAJOR_PROFILE: [f64; PITCH_CLASSES] = [
    1.00, 0.10, 0.45, 0.10, 0.70, 0.50, 0.10, 0.85, 0.10, 0.50, 0.10, 0.40,
];
const MINOR_PROFILE: [f64; PITCH_CLASSES] = [
    1.00, 0.10, 0.45, 0.75, 0.10, 0.50, 0.10, 0.85, 0.45, 0.10, 0.55, 0.15,
];

/// The analyser's settings, hashed into its cache key.
const SETTINGS: &str = concat!(
    "tuning 100-2000Hz circular hz-weighted power 0.2308; chroma 200-5000Hz cos2 frame-normalised floor 0.01;",
    "harmonic share 0.25 over chroma band segment 2s; profiles natural-minor v1 pearson; margin 0.1"
);

#[derive(Debug, Clone, Copy)]
struct Peak {
    frame: u32,
    hz: f32,
    /// The peak's magnitude over the loudest peak in its frame.
    weight: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct FrameEnergy {
    harmonic: f32,
    percussive: f32,
}

/// The harmonic peaks of a track, ready for tuning and key estimation.
pub struct KeyAudio {
    peaks: Vec<Peak>,
    frames: Vec<FrameEnergy>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyEstimate {
    /// Its confidence, from 0 to 1, is how well the best profile fits times how far it leads
    /// the runner-up.
    pub reading: KeyReading,
    /// The tuning-corrected chroma of the pitched stretches, summing to 1.
    pub chroma: Chroma,
}

impl KeyAudio {
    /// From decoded interleaved samples at any rate.
    pub fn from_interleaved(
        samples: &[f32],
        sample_rate: u32,
        channels: usize,
    ) -> Result<Self, AnalysisError> {
        let mut audio = Self::empty();
        let mut front_end = FrontEnd::new(sample_rate, channels)?;
        let mut on_frame = |frame: SeparatedFrame<'_>| audio.add_frame(&frame);
        front_end.push(samples, &mut on_frame)?;
        front_end.finish(&mut on_frame)?;
        Ok(audio)
    }

    /// Nothing yet, for a front end to fill through `add_frame`.
    pub(crate) fn empty() -> Self {
        Self {
            peaks: Vec::new(),
            frames: Vec::new(),
        }
    }

    pub(crate) fn add_frame(&mut self, frame: &SeparatedFrame<'_>) {
        let energy = |bins: &[f32]| bins.iter().map(|value| value * value).sum::<f32>();
        let index = self.frames.len() as u32;
        let band = bin_at(CHROMA_HZ.0)..=bin_at(CHROMA_HZ.1);
        self.frames.push(FrameEnergy {
            harmonic: energy(&frame.harmonic[band.clone()]),
            percussive: energy(&frame.percussive[band]),
        });
        let first = bin_at(TUNING_HZ.0.min(CHROMA_HZ.0)).max(1);
        let last = bin_at(TUNING_HZ.1.max(CHROMA_HZ.1)).min(SPECTRUM_BINS - 2);
        let spectrum = frame.harmonic;
        let start = self.peaks.len();
        let mut loudest = 0.0f32;
        for bin in first..=last {
            let (before, here, after) = (spectrum[bin - 1], spectrum[bin], spectrum[bin + 1]);
            if here <= before || here < after || here <= 0.0 {
                continue;
            }
            let hz = (bin as f64 + vertex_offset(before, here, after)) * bin_hz();
            self.peaks.push(Peak {
                frame: index,
                hz: hz as f32,
                weight: here,
            });
            loudest = loudest.max(here);
        }
        let kept = self.peaks[start..]
            .iter()
            .filter(|peak| peak.weight >= loudest * PEAK_FLOOR)
            .map(|peak| Peak {
                weight: peak.weight / loudest,
                ..*peak
            })
            .collect::<Vec<_>>();
        self.peaks.truncate(start);
        self.peaks.extend(kept);
    }

    pub fn duration_s(&self) -> f64 {
        self.frames.len() as f64 / FRAMES_PER_SECOND
    }

    /// Which frames belong to pitched stretches. A stretch runs from one entry of `bars_s` to
    /// the next; with no bars, the track is cut into 2-second stretches.
    fn pitched_frames(&self, bars_s: &[f64]) -> Vec<bool> {
        let mut bounds: Vec<usize> = if bars_s.is_empty() {
            let step = (DEFAULT_SEGMENT_S * FRAMES_PER_SECOND).round() as usize;
            (0..self.frames.len()).step_by(step.max(1)).collect()
        } else {
            bars_s
                .iter()
                .map(|bar| (bar.max(0.0) * FRAMES_PER_SECOND).round() as usize)
                .collect()
        };
        bounds.insert(0, 0);
        bounds.push(self.frames.len());
        bounds.sort_unstable();
        bounds.dedup();
        let mut pitched = vec![false; self.frames.len()];
        for span in bounds.windows(2) {
            let range = span[0].min(self.frames.len())..span[1].min(self.frames.len());
            let (harmonic, percussive) =
                self.frames[range.clone()]
                    .iter()
                    .fold((0.0f64, 0.0f64), |(h, p), frame| {
                        (
                            h + f64::from(frame.harmonic),
                            p + f64::from(frame.percussive),
                        )
                    });
            let total = harmonic + percussive;
            if total > 0.0 && harmonic / total >= MIN_HARMONIC_RATIO {
                pitched[range].fill(true);
            }
        }
        pitched
    }

    /// The tuning offset in cents from the peaks of the pitched frames.
    fn tuning_cents(&self, pitched: &[bool]) -> Option<f64> {
        let (mut cos, mut sin) = (0.0f64, 0.0f64);
        for peak in self.pitched_peaks(pitched, TUNING_HZ) {
            let angle = std::f64::consts::TAU * cents_from_a440(peak.hz).rem_euclid(100.0) / 100.0;
            let weight = f64::from(peak.weight).powi(2);
            cos += weight * angle.cos();
            sin += weight * angle.sin();
        }
        (cos.hypot(sin) > 0.0).then(|| sin.atan2(cos) * 100.0 / std::f64::consts::TAU)
    }

    fn chroma(&self, pitched: &[bool], tuning_cents: f64) -> Chroma {
        let mut chroma = Chroma::default();
        for peak in self.pitched_peaks(pitched, CHROMA_HZ) {
            let semitones = 69.0 + (cents_from_a440(peak.hz) - tuning_cents) / 100.0;
            let nearest = semitones.round();
            let spread = (std::f64::consts::PI * (semitones - nearest)).cos();
            let pitch_class = (nearest as i64).rem_euclid(PITCH_CLASSES as i64) as usize;
            chroma.0[pitch_class] += f64::from(peak.weight) * spread * spread;
        }
        chroma
    }

    fn pitched_peaks<'a>(
        &'a self,
        pitched: &'a [bool],
        (low, high): (f64, f64),
    ) -> impl Iterator<Item = &'a Peak> {
        self.peaks.iter().filter(move |peak| {
            pitched[peak.frame as usize] && (low..=high).contains(&f64::from(peak.hz))
        })
    }

    fn estimate(&self, bars_s: &[f64]) -> Option<KeyEstimate> {
        let pitched = self.pitched_frames(bars_s);
        let tuning = self.tuning_cents(&pitched)?;
        let chroma = self.chroma(&pitched, tuning).normalised()?;
        let mut scores: Vec<(f64, Key)> = Vec::with_capacity(2 * PITCH_CLASSES);
        for (mode, profile) in [(Mode::Major, MAJOR_PROFILE), (Mode::Minor, MINOR_PROFILE)] {
            for tonic in 0..PITCH_CLASSES {
                let relative = chroma.rotated(-(tonic as i32));
                scores.push((
                    correlation(&relative.0, &profile),
                    Key::from_tonic(tonic as u8, mode),
                ));
            }
        }
        scores.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (best, key) = scores[0];
        let margin = best - scores[1].0;
        let confidence = best.clamp(0.0, 1.0) * (margin / CERTAIN_MARGIN).clamp(0.0, 1.0);
        Some(KeyEstimate {
            reading: KeyReading {
                key,
                tuning_cents: tuning.clamp(-50.0, 50.0) as f32,
                confidence: confidence as f32,
            },
            chroma,
        })
    }
}

pub(crate) fn bin_hz() -> f64 {
    f64::from(SAMPLE_RATE) / FFT_SIZE as f64
}

pub(crate) fn bin_at(hz: f64) -> usize {
    (hz / bin_hz()).round() as usize
}

/// Where a spectral peak's true top sits, from -0.5 to 0.5 bins off the middle bin, from a
/// parabola through the three magnitudes raised to 0.2308. That power makes a Hann window's main
/// lobe almost a parabola, where the usual log magnitudes leave a bias of a few cents at 200 Hz
/// (Werner and Germain, "Sinusoidal parameter estimation using quadratic interpolation around
/// power-scaled magnitude spectrum peaks", Applied Sciences 2016).
pub(crate) fn vertex_offset(before: f32, here: f32, after: f32) -> f64 {
    let scale = |magnitude: f32| f64::from(magnitude.max(0.0)).powf(HANN_PEAK_POWER);
    let (a, b, c) = (scale(before), scale(here), scale(after));
    let curve = a - 2.0 * b + c;
    if curve.abs() < f64::EPSILON {
        0.0
    } else {
        (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
    }
}

pub(crate) fn cents_from_a440(hz: f32) -> f64 {
    1_200.0 * (f64::from(hz) / 440.0).log2()
}

fn correlation(a: &[f64; PITCH_CLASSES], b: &[f64; PITCH_CLASSES]) -> f64 {
    let mean = |values: &[f64; PITCH_CLASSES]| values.iter().sum::<f64>() / PITCH_CLASSES as f64;
    let (mean_a, mean_b) = (mean(a), mean(b));
    let (mut cross, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        cross += (x - mean_a) * (y - mean_b);
        var_a += (x - mean_a).powi(2);
        var_b += (y - mean_b).powi(2);
    }
    let spread = (var_a * var_b).sqrt();
    if spread > 0.0 { cross / spread } else { 0.0 }
}

/// Key and tuning detection. Plain DSP on the front end's harmonic part, so it runs on every
/// track as it arrives.
pub struct KeyDetector;

impl KeyDetector {
    /// The key and tuning of the track. `bars_s` are bar starts from the beat grid, if there is
    /// one. `None` when nothing in the track is pitched.
    pub fn detect(&self, audio: &KeyAudio, bars_s: &[f64]) -> Option<KeyEstimate> {
        audio.estimate(bars_s)
    }
}

impl Analyser for KeyDetector {
    fn name(&self) -> &'static str {
        "key"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn param_hash(&self) -> [u8; 32] {
        blake3::hash(SETTINGS.as_bytes()).into()
    }

    fn tier(&self) -> AnalyserTier {
        AnalyserTier::Cpu
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vertex_lands_between_bins_on_a_sampled_parabola() {
        let at = |x: f64| (4.0 - (x - 0.3).powi(2)).powf(1.0 / HANN_PEAK_POWER) as f32;
        let offset = vertex_offset(at(-1.0), at(0.0), at(1.0));
        assert!((offset - 0.3).abs() < 1e-6, "{offset}");
    }

    #[test]
    fn each_profile_scores_its_own_tonic_highest() {
        let profile = Chroma(MINOR_PROFILE).rotated(9);
        let at_a = correlation(&profile.rotated(-9).0, &MINOR_PROFILE);
        let at_c = correlation(&profile.rotated(0).0, &MAJOR_PROFILE);
        assert!(at_a > at_c);
        assert!((at_a - 1.0).abs() < 1e-9);
    }
}

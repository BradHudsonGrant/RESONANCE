//! Phrases and proposed cues from a track's bar summaries. The rules live in
//! `resonance_core::phrase`; this places each proposed cue on its downbeat in seconds and moves
//! it to the upward zero-crossing there, so a cue or loop fires without a click.

use resonance_core::bar_summary::BEATS_PER_BAR;
use resonance_core::phrase::{self, PhraseResult, ProposedCue};

use crate::bars::BarAnalysis;
use crate::beats::upward_zero_crossing;
use crate::{Analyser, AnalyserTier};

/// How far either side of a downbeat to look for a zero-crossing: 0.5 ms.
const ZERO_CROSSING_S: f64 = 0.0005;

/// Phrase roles and proposed cues. Plain rules on the bar summaries, so it runs on the CPU.
pub struct Phrases;

impl Phrases {
    /// `samples` are the decoded interleaved samples the bars were read from.
    pub fn analyse(
        &self,
        bars: &BarAnalysis,
        samples: &[f32],
        sample_rate: u32,
        channels: usize,
    ) -> PhraseResult {
        let mut summaries = bars.bars.clone();
        let found = phrase::analyse(&mut summaries);
        let snap = |seconds: f64| snap_to_zero_crossing(samples, sample_rate, channels, seconds);
        let cues = found
            .cues
            .iter()
            .filter_map(|cue| {
                let start = *bars.bar_starts_s.get(cue.bar)?;
                let end_s = (cue.bar_count > 0)
                    .then(|| bar_start(bars, cue.bar + cue.bar_count))
                    .flatten()
                    .map(snap);
                Some(ProposedCue {
                    kind: cue.kind,
                    position_s: snap(start),
                    end_s,
                    confidence: cue.confidence,
                })
            })
            .collect();
        PhraseResult {
            bars: summaries,
            phrases: found.phrases,
            edges: found.edges,
            cues,
        }
    }
}

/// When bar `index` starts. The bar after the last one starts where the last one ends, a bar
/// at its own tempo later.
fn bar_start(bars: &BarAnalysis, index: usize) -> Option<f64> {
    if let Some(start) = bars.bar_starts_s.get(index) {
        return Some(*start);
    }
    let last = index.checked_sub(1)?;
    let start = *bars.bar_starts_s.get(last)?;
    let bpm = bars.bars.get(last)?.local_bpm();
    (index == bars.bar_starts_s.len() && bpm > 0.0)
        .then(|| start + 60.0 * BEATS_PER_BAR as f64 / bpm)
}

/// The upward zero-crossing of the summed channels nearest `seconds`, looking 0.5 ms either way.
fn snap_to_zero_crossing(samples: &[f32], sample_rate: u32, channels: usize, seconds: f64) -> f64 {
    let channels = channels.max(1);
    let rate = f64::from(sample_rate.max(1));
    let frames = samples.len() / channels;
    if frames == 0 {
        return seconds.max(0.0);
    }
    let reach = (rate * ZERO_CROSSING_S).round() as usize;
    let sample = ((seconds * rate).round().max(0.0) as usize).min(frames - 1);
    let first = sample.saturating_sub(reach + 1);
    let last = (sample + reach + 1).min(frames);
    let mono: Vec<f32> = samples[first * channels..last * channels]
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum())
        .collect();
    (first + upward_zero_crossing(&mono, sample - first, reach)) as f64 / rate
}

impl Analyser for Phrases {
    fn name(&self) -> &'static str {
        phrase::ANALYSER_NAME
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn param_hash(&self) -> [u8; 32] {
        blake3::hash(phrase::settings().as_bytes()).into()
    }

    fn tier(&self) -> AnalyserTier {
        AnalyserTier::Cpu
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cue_moves_to_the_upward_zero_crossing_of_both_channels() {
        let rate = 48_000u32;
        // A 1 kHz sine in both channels that rises through zero at 0.5 s.
        let samples: Vec<f32> = (0..rate as usize)
            .flat_map(|n| {
                let t = n as f64 / f64::from(rate) - 0.5;
                let value = (std::f64::consts::TAU * 1_000.0 * t).sin() as f32;
                [value, value]
            })
            .collect();
        let snapped = snap_to_zero_crossing(&samples, rate, 2, 0.500_2);
        assert!((snapped - 0.5).abs() < 1.5 / f64::from(rate), "{snapped}");
        let index = (snapped * f64::from(rate)).round() as usize;
        assert!(samples[2 * (index - 1)] <= 0.0 && samples[2 * index] > 0.0);
    }
}

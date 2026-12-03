//! The shared front-end pass gives key detection and the bar features what they read on their
//! own.

use std::f64::consts::TAU;

use resonance_analysis::bars::{BarAudio, BarFeatures};
use resonance_analysis::key::{KeyAudio, KeyDetector};
use resonance_analysis::track::TrackAudio;
use resonance_core::analysis::BeatGrid;

const RATE: u32 = 48_000;
const BEAT_S: f64 = 0.5;
const BEATS: usize = 48;

/// An A minor chord over a click on every beat, in stereo with the click on the left only, so
/// the mono mix and the resampler both matter.
fn chord_over_clicks() -> Vec<f32> {
    let frames = (f64::from(RATE) * BEAT_S * BEATS as f64) as usize;
    let mut samples = Vec::with_capacity(frames * 2);
    for frame in 0..frames {
        let t = frame as f64 / f64::from(RATE);
        let chord = [220.0, 261.63, 329.63]
            .iter()
            .map(|hz| 0.15 * (TAU * hz * t).sin())
            .sum::<f64>();
        let since_beat = t % BEAT_S;
        let click = if since_beat < 0.002 { 0.8 } else { 0.0 };
        samples.push((chord + click) as f32);
        samples.push(chord as f32);
    }
    samples
}

fn grid() -> BeatGrid {
    BeatGrid {
        bpm: 60.0 / BEAT_S,
        beats_s: (0..=BEATS).map(|beat| beat as f64 * BEAT_S).collect(),
        first_downbeat: 0,
    }
}

#[test]
fn one_pass_reads_the_key_and_bars_as_separate_passes_do() {
    let samples = chord_over_clicks();
    let bar_starts: Vec<f64> = (0..BEATS / 4)
        .map(|bar| bar as f64 * 4.0 * BEAT_S)
        .collect();
    let tuning_cents = 15.0;

    let separate_key = KeyAudio::from_interleaved(&samples, RATE, 2).expect("key audio");
    let separate_bars =
        BarAudio::from_interleaved(&samples, RATE, 2, tuning_cents).expect("bar audio");
    let shared = TrackAudio::from_interleaved(&samples, RATE, 2).expect("track audio");

    let key = KeyDetector.detect(shared.key(), &bar_starts);
    assert!(key.is_some());
    assert_eq!(key, KeyDetector.detect(&separate_key, &bar_starts));
    assert_eq!(
        BarFeatures.analyse(&shared.into_bars(tuning_cents), &grid()),
        BarFeatures.analyse(&separate_bars, &grid())
    );
}

//! Key and tuning on made-up tracks whose chords and tuning are known.

use std::f64::consts::TAU;

use resonance_analysis::key::{KeyAudio, KeyDetector};

const RATE: f64 = 44_100.0;
const CHORD_S: f64 = 2.0;

/// A repeatable noise source, so every run builds the same track.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

fn hz(midi: f64, tuning_cents: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0 + tuning_cents / 1_200.0)
}

/// A minor, F major, G major, A minor: i, VI, VII, i, with a bass note under each chord. The
/// notes are a fundamental with two softer harmonics, as a pad or a piano roughly is.
fn a_minor_loop(cycles: usize, tuning_cents: f64) -> Vec<f64> {
    let chords: [&[f64]; 4] = [
        &[45.0, 57.0, 60.0, 64.0],
        &[41.0, 53.0, 57.0, 60.0],
        &[43.0, 55.0, 59.0, 62.0],
        &[45.0, 57.0, 60.0, 64.0],
    ];
    let length = (CHORD_S * RATE) as usize;
    let mut out = Vec::with_capacity(cycles * chords.len() * length);
    for chord in chords.iter().cycle().take(cycles * chords.len()) {
        for n in 0..length {
            let t = n as f64 / RATE;
            let fade = (t / 0.01).min((CHORD_S - t) / 0.01).min(1.0);
            let mut sample = 0.0;
            for note in *chord {
                let f = hz(*note, tuning_cents);
                for (harmonic, level) in [(1.0, 1.0), (2.0, 0.5), (3.0, 0.3)] {
                    sample += level * (TAU * f * harmonic * t).sin();
                }
            }
            out.push(0.08 * fade * sample);
        }
    }
    out
}

/// Kicks on every beat at 128 BPM with a noisy hat between them, and nothing pitched.
fn drums(seconds: f64) -> Vec<f64> {
    let mut out = vec![0.0; (seconds * RATE) as usize];
    let mut noise = Noise(11);
    let beat = (60.0 / 128.0 * RATE) as usize;
    for start in (0..out.len()).step_by(beat) {
        let mut phase = 0.0;
        for n in 0..(0.25 * RATE) as usize {
            let Some(sample) = out.get_mut(start + n) else {
                break;
            };
            let t = n as f64 / RATE;
            phase += TAU * (50.0 + 100.0 * (-t / 0.03).exp()) / RATE;
            *sample += 0.8 * (-t / 0.08).exp() * phase.sin();
        }
        for n in 0..(0.05 * RATE) as usize {
            if let Some(sample) = out.get_mut(start + beat / 2 + n) {
                *sample += 0.3 * (-(n as f64) / (0.01 * RATE)).exp() * noise.next();
            }
        }
    }
    out
}

fn detect(mono: &[f64]) -> Option<resonance_analysis::key::KeyEstimate> {
    let samples: Vec<f32> = mono.iter().map(|sample| *sample as f32).collect();
    let audio = KeyAudio::from_interleaved(&samples, 44_100, 1).expect("front end");
    KeyDetector.detect(&audio, &[])
}

#[test]
fn a_minor_at_concert_pitch_is_8a() {
    let estimate = detect(&a_minor_loop(3, 0.0)).expect("estimate");
    assert_eq!(estimate.reading.key.camelot(), "8A", "{estimate:?}");
    assert!(estimate.reading.tuning_cents.abs() <= 2.0, "{estimate:?}");
    assert!(estimate.reading.confidence > 0.5, "{estimate:?}");
}

#[test]
fn a_record_32_cents_flat_keeps_its_key_and_reports_the_offset() {
    let estimate = detect(&a_minor_loop(3, -32.0)).expect("estimate");
    assert_eq!(estimate.reading.key.camelot(), "8A", "{estimate:?}");
    assert!(
        (estimate.reading.tuning_cents + 32.0).abs() <= 2.0,
        "{}",
        estimate.reading.tuning_cents
    );
}

#[test]
fn a_drum_intro_does_not_pull_the_key() {
    let mut track = drums(32.0);
    let body = a_minor_loop(2, 0.0);
    let drum_bed = drums(body.len() as f64 / RATE);
    track.extend(body.iter().zip(&drum_bed).map(|(chord, drum)| chord + drum));
    let estimate = detect(&track).expect("estimate");
    assert_eq!(estimate.reading.key.camelot(), "8A", "{estimate:?}");
}

#[test]
fn a_drum_tool_has_no_key() {
    assert_eq!(detect(&drums(16.0)), None);
}

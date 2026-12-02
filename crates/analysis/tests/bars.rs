//! Bar features on made-up tracks whose grooves, low ends and voices are known.

use std::f64::consts::TAU;

use resonance_analysis::bars::{BarAnalysis, BarAudio, BarFeatures};
use resonance_core::analysis::BeatGrid;
use resonance_core::bar_summary::{C0_HZ, encode_bars, unit_value};

const RATE: f64 = 44_100.0;
const BPM: f64 = 128.0;
/// Silence before bar 1, so the first bar is not at the very start of the file.
const LEAD_S: f64 = 0.5;

fn beat_s() -> f64 {
    60.0 / BPM
}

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

struct Track {
    samples: Vec<f64>,
    bars: usize,
    noise: Noise,
}

impl Track {
    fn new(bars: usize) -> Self {
        let seconds = LEAD_S + bars as f64 * 4.0 * beat_s() + 1.0;
        Self {
            samples: vec![0.0; (seconds * RATE) as usize],
            bars,
            noise: Noise(7),
        }
    }

    /// The time of sixteenth `step` of `bar`, at `phase` of the way into its beat.
    fn at(bar: usize, beat: usize, phase: f64) -> f64 {
        LEAD_S + ((bar * 4 + beat) as f64 + phase) * beat_s()
    }

    fn add(&mut self, at_s: f64, length_s: f64, mut sample: impl FnMut(f64, &mut Noise) -> f64) {
        let start = (at_s * RATE).round() as usize;
        for n in 0..(length_s * RATE) as usize {
            let t = n as f64 / RATE;
            let value = sample(t, &mut self.noise);
            if let Some(out) = self.samples.get_mut(start + n) {
                *out += value;
            }
        }
    }

    /// A kick sweeping from 150 Hz down to 50 Hz, fading with time constant `decay_s`.
    fn kick(&mut self, at_s: f64, decay_s: f64) {
        let mut phase = 0.0;
        self.add(at_s, 0.4, move |t, _| {
            phase += TAU * (50.0 + 100.0 * (-t / 0.03).exp()) / RATE;
            0.8 * (-t / decay_s).exp() * phase.sin()
        });
    }

    /// A held 50 Hz sub, as an 808 sustained across the beat.
    fn sub(&mut self, at_s: f64, length_s: f64) {
        self.add(at_s, length_s, move |t, _| {
            let fade = (t / 0.005).min((length_s - t) / 0.005).clamp(0.0, 1.0);
            0.6 * fade * (TAU * 50.0 * t).sin()
        });
    }

    /// A short burst of noise with its low end taken off, as a closed hat.
    fn hat(&mut self, at_s: f64) {
        let mut previous = 0.0;
        self.add(at_s, 0.03, move |t, noise| {
            let value = noise.next();
            let high = value - previous;
            previous = value;
            0.25 * (-t / 0.008).exp() * high
        });
    }

    /// A noise burst over a 200 Hz body, as a snare.
    fn snare(&mut self, at_s: f64) {
        self.add(at_s, 0.15, |t, noise| {
            let envelope = (-t / 0.04).exp();
            envelope * (0.3 * noise.next() + 0.4 * (TAU * 200.0 * t).sin())
        });
    }

    /// A sung vowel near "ah": harmonics shaped by formants at 700, 1,200 and 2,600 Hz, one note
    /// a second, with vibrato of `vibrato_cents` either side at 5.5 Hz.
    fn voice(&mut self, notes_hz: &[f64], vibrato_cents: f64, formants: bool) {
        let seconds = self.bars as f64 * 4.0 * beat_s();
        for (index, hz) in notes_hz.iter().cycle().take(seconds as usize).enumerate() {
            let mut phase = 0.0;
            let hz = *hz;
            self.add(LEAD_S + index as f64, 1.0, move |t, _| {
                let fade = (t / 0.02).min((1.0 - t) / 0.02).clamp(0.0, 1.0);
                let cents = vibrato_cents * (TAU * 5.5 * t).sin();
                phase += TAU * hz * 2f64.powf(cents / 1_200.0) / RATE;
                let mut value = 0.0;
                for harmonic in 1..=15 {
                    let at = hz * harmonic as f64;
                    let level = if formants {
                        [(700.0, 150.0), (1_200.0, 200.0), (2_600.0, 300.0)]
                            .iter()
                            .map(|(centre, width)| (-((at - centre) / width).powi(2)).exp())
                            .sum::<f64>()
                            + 0.05
                    } else {
                        1.0 / harmonic as f64
                    };
                    value += level * (phase * harmonic as f64).sin();
                }
                0.1 * fade * value
            });
        }
    }

    fn grid(&self) -> BeatGrid {
        BeatGrid {
            bpm: BPM,
            beats_s: (0..=self.bars * 4)
                .map(|beat| LEAD_S + beat as f64 * beat_s())
                .collect(),
            first_downbeat: 0,
        }
    }

    fn analyse(&self) -> BarAnalysis {
        let samples: Vec<f32> = self.samples.iter().map(|sample| *sample as f32).collect();
        let audio = BarAudio::from_interleaved(&samples, RATE as u32, 1, 0.0).expect("front end");
        BarFeatures.analyse(&audio, &self.grid())
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// Kicks on every beat and a hat on every sixteenth, the off-beat ones at `swing` of the beat.
fn sixteenths(swing: f64) -> Track {
    let mut track = Track::new(8);
    for bar in 0..track.bars {
        for beat in 0..4 {
            track.kick(Track::at(bar, beat, 0.0), 0.08);
            for phase in [0.0, swing, 0.5, 0.5 + swing] {
                track.hat(Track::at(bar, beat, phase));
            }
        }
    }
    track
}

#[test]
fn straight_sixteenths_read_25_percent_and_swung_ones_29() {
    let straight = sixteenths(0.25).analyse();
    let swung = sixteenths(0.287).analyse();
    let phase = |analysis: &BarAnalysis| {
        median(analysis.bars.iter().map(|bar| bar.swing_phase()).collect())
    };
    let (straight_phase, swung_phase) = (phase(&straight), phase(&swung));
    assert!(
        (straight_phase - 0.25).abs() < 0.01,
        "straight {straight_phase}"
    );
    assert!((swung_phase - 0.287).abs() < 0.01, "swung {swung_phase}");

    assert_eq!(straight.bars.len(), 8);
    assert_eq!(straight.bar_starts_s[1], LEAD_S + 4.0 * beat_s());
    assert_eq!(encode_bars(&straight.bars).len(), 8 * 48);
    assert_eq!(straight.profile.curve.len(), 8);
    assert!(straight.bars.iter().all(|bar| bar.local_bpm_x100 == 12_800));
}

#[test]
fn four_on_the_floor_is_less_syncopated_than_a_broken_beat() {
    let mut straight = Track::new(8);
    let mut broken = Track::new(8);
    for bar in 0..8 {
        for beat in 0..4 {
            straight.kick(Track::at(bar, beat, 0.0), 0.08);
            for track in [&mut straight, &mut broken] {
                track.hat(Track::at(bar, beat, 0.5));
            }
        }
        for step in [0, 3, 10] {
            broken.kick(Track::at(bar, step / 4, (step % 4) as f64 / 4.0), 0.08);
        }
        for step in [6, 14] {
            broken.snare(Track::at(bar, step / 4, (step % 4) as f64 / 4.0));
        }
    }
    let syncopation = |analysis: &BarAnalysis| {
        median(
            analysis
                .bars
                .iter()
                .map(|bar| f64::from(bar.lhl_syncopation))
                .collect(),
        )
    };
    let (even, uneven) = (
        syncopation(&straight.analyse()),
        syncopation(&broken.analyse()),
    );
    assert!(even <= 1.0, "four on the floor {even}");
    assert!(uneven >= 3.0, "broken beat {uneven}");
}

#[test]
fn a_short_kick_leaves_space_that_a_held_808_fills() {
    let mut kick = Track::new(8);
    let mut held = Track::new(8);
    for bar in 0..8 {
        for beat in 0..4 {
            kick.kick(Track::at(bar, beat, 0.0), 0.04);
            held.sub(Track::at(bar, beat, 0.0), beat_s());
        }
    }
    let (kick, held) = (kick.analyse(), held.analyse());
    let duty = |analysis: &BarAnalysis| {
        median(
            analysis
                .bars
                .iter()
                .map(|bar| unit_value(bar.sub_bass_duty))
                .collect(),
        )
    };
    assert!(duty(&kick) < 0.4, "kick duty {}", duty(&kick));
    assert!(duty(&held) > 0.8, "808 duty {}", duty(&held));

    let decay = median(
        kick.bars
            .iter()
            .map(|bar| f64::from(bar.kick_decay_ms) * 2.0)
            .collect(),
    );
    assert!((30.0..70.0).contains(&decay), "kick decay {decay} ms");
    assert!(kick.bars[3].kick_crest_db > held.bars[3].kick_crest_db + 8 * 6);
    let sub_hz = C0_HZ * 2f64.powf(f64::from(held.bars[3].sub_bass_f0_cents) / 1_200.0);
    assert!((sub_hz - 50.0).abs() < 2.0, "808 at {sub_hz} Hz");
}

#[test]
fn a_voice_with_vibrato_reads_as_vocal_and_drums_and_a_steady_lead_do_not() {
    let notes = [220.0, 246.9, 261.6, 293.7];
    let mut voice = Track::new(4);
    voice.voice(&notes, 40.0, true);
    let mut lead = Track::new(4);
    lead.voice(&notes, 0.0, false);
    let mut drums = Track::new(4);
    for bar in 0..4 {
        for beat in 0..4 {
            drums.kick(Track::at(bar, beat, 0.0), 0.08);
            drums.hat(Track::at(bar, beat, 0.5));
        }
        drums.snare(Track::at(bar, 1, 0.0));
        drums.snare(Track::at(bar, 3, 0.0));
    }
    let activity = |track: &Track| {
        let analysis = track.analyse();
        median(
            analysis
                .bars
                .iter()
                .map(|bar| unit_value(bar.vocal_activity))
                .collect(),
        )
    };
    let (sung, synth, beat) = (activity(&voice), activity(&lead), activity(&drums));
    assert!(sung > 0.6, "voice {sung}");
    assert!(beat < 0.05, "drums {beat}");
    assert!(
        synth < sung - 0.2,
        "steady lead {synth} against voice {sung}"
    );
}

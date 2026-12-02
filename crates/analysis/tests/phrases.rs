//! Phrases and proposed cues on a made-up club track whose sections are known.

use std::f64::consts::TAU;

use resonance_analysis::bars::{BarAudio, BarFeatures};
use resonance_analysis::phrases::Phrases;
use resonance_core::analysis::BeatGrid;
use resonance_core::bar_summary::SectionRole;
use resonance_core::phrase::CueProposalKind;

const RATE: f64 = 44_100.0;
const BPM: f64 = 128.0;
const LEAD_S: f64 = 0.5;

fn beat_s() -> f64 {
    60.0 / BPM
}

fn bar_s() -> f64 {
    4.0 * beat_s()
}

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
    noise: Noise,
}

impl Track {
    fn new(bars: usize) -> Self {
        let seconds = LEAD_S + bars as f64 * bar_s() + 1.0;
        Self {
            samples: vec![0.0; (seconds * RATE) as usize],
            noise: Noise(11),
        }
    }

    fn beat_at(bar: usize, beat: f64) -> f64 {
        LEAD_S + (bar as f64 * 4.0 + beat) * beat_s()
    }

    fn add(&mut self, at_s: f64, length_s: f64, mut sample: impl FnMut(f64, &mut Noise) -> f64) {
        let start = (at_s * RATE).round() as usize;
        for n in 0..(length_s * RATE) as usize {
            let value = sample(n as f64 / RATE, &mut self.noise);
            if let Some(out) = self.samples.get_mut(start + n) {
                *out += value;
            }
        }
    }

    fn kick(&mut self, at_s: f64) {
        let mut phase = 0.0;
        self.add(at_s, 0.3, move |t, _| {
            phase += TAU * (50.0 + 100.0 * (-t / 0.03).exp()) / RATE;
            0.7 * (-t / 0.03).exp() * phase.sin()
        });
    }

    /// A 55 Hz bass on the off-beat, held to the next kick.
    fn bass(&mut self, at_s: f64) {
        let length = beat_s() / 2.0;
        self.add(at_s, length, move |t, _| {
            let fade = (t / 0.005).min((length - t) / 0.005).clamp(0.0, 1.0);
            0.45 * fade * (TAU * 55.0 * t).sin()
        });
    }

    fn hat(&mut self, at_s: f64, level: f64) {
        let mut previous = 0.0;
        self.add(at_s, 0.03, move |t, noise| {
            let value = noise.next();
            let high = value - previous;
            previous = value;
            level * (-t / 0.008).exp() * high
        });
    }

    fn snare(&mut self, at_s: f64, level: f64) {
        self.add(at_s, 0.12, move |t, noise| {
            level * (-t / 0.04).exp() * (0.6 * noise.next() + 0.4 * (TAU * 200.0 * t).sin())
        });
    }

    /// An A minor pad, one bar long.
    fn pad(&mut self, bar: usize) {
        self.add(Self::beat_at(bar, 0.0), bar_s(), |t, _| {
            let fade = (t / 0.01).min((bar_s() - t) / 0.01).clamp(0.0, 1.0);
            [220.0, 261.63, 329.63, 440.0]
                .iter()
                .map(|hz| (TAU * hz * t).sin() + 0.3 * (TAU * 2.0 * hz * t).sin())
                .sum::<f64>()
                * 0.05
                * fade
        });
    }

    /// Noise that brightens and swells over the bar, `progress` of the way through a buildup.
    fn riser(&mut self, bar: usize, progress: f64) {
        let mut previous = 0.0;
        self.add(Self::beat_at(bar, 0.0), bar_s(), move |t, noise| {
            let share = progress + t / bar_s() / 8.0;
            let value = noise.next();
            let high = value - previous * (1.0 - share);
            previous = value;
            0.05 * (0.3 + share) * high
        });
    }

    fn drums(&mut self, bar: usize, bass: bool) {
        for beat in 0..4 {
            self.kick(Self::beat_at(bar, beat as f64));
            self.hat(Self::beat_at(bar, beat as f64 + 0.5), 0.35);
            if bass {
                self.bass(Self::beat_at(bar, beat as f64 + 0.5));
            }
        }
    }

    fn grid(bars: usize) -> BeatGrid {
        BeatGrid {
            bpm: BPM,
            beats_s: (0..=bars * 4)
                .map(|beat| LEAD_S + beat as f64 * beat_s())
                .collect(),
            first_downbeat: 0,
        }
    }
}

/// 16 bars of kick and hats, an 8-bar riser with a snare roll and no kick, a 32-bar drop with
/// bass and pad, a 16-bar breakdown of pad alone, a second 32-bar drop and an 8-bar outro of
/// kick and hats.
fn structured_track() -> (Vec<f32>, BeatGrid) {
    const BARS: usize = 112;
    let mut track = Track::new(BARS);
    for bar in 0..16 {
        track.drums(bar, false);
    }
    for bar in 16..24 {
        let progress = (bar - 16) as f64 / 8.0;
        track.riser(bar, progress);
        let hits = if bar < 20 { 4 } else { 8 };
        for hit in 0..hits {
            let beat = hit as f64 * 4.0 / hits as f64;
            track.snare(Track::beat_at(bar, beat), 0.2 + 0.3 * progress);
        }
    }
    for bar in (24..56).chain(72..104) {
        track.drums(bar, true);
        track.pad(bar);
    }
    for bar in 56..72 {
        track.pad(bar);
    }
    for bar in 104..112 {
        track.drums(bar, false);
    }
    let samples = track.samples.iter().map(|sample| *sample as f32).collect();
    (samples, Track::grid(BARS))
}

#[test]
fn a_structured_track_splits_into_its_sections_and_proposes_its_cues() {
    let (samples, grid) = structured_track();
    let audio = BarAudio::from_interleaved(&samples, RATE as u32, 1, 0.0).expect("front end");
    let bars = BarFeatures.analyse(&audio, &grid);
    assert_eq!(bars.bars.len(), 112);
    let result = Phrases.analyse(&bars, &samples, RATE as u32, 1);

    use SectionRole::*;
    let spans: Vec<(usize, usize, SectionRole)> = result
        .phrases
        .iter()
        .map(|phrase| (phrase.start_bar, phrase.bar_count, phrase.role))
        .collect();
    assert_eq!(
        spans,
        vec![
            (0, 16, Intro),
            (16, 8, Buildup),
            (24, 32, Drop),
            (56, 16, Breakdown),
            (72, 32, Drop),
            (104, 8, Outro),
        ]
    );
    assert_eq!(result.bars[60].section_role, Breakdown.byte());

    let at_bar = |bar: usize| Track::beat_at(bar, 0.0);
    let near = |seconds: f64, bar: usize| (seconds - at_bar(bar)).abs() < 0.001;
    let of = |kind| {
        result
            .cues
            .iter()
            .filter(move |cue| cue.kind == kind)
            .collect::<Vec<_>>()
    };
    assert!(near(of(CueProposalKind::MixIn)[0].position_s, 0));
    let drops = of(CueProposalKind::Drop);
    assert_eq!(drops.len(), 2);
    assert!(near(drops[0].position_s, 24) && near(drops[1].position_s, 72));
    assert!(near(of(CueProposalKind::Buildup)[0].position_s, 16));
    assert!(near(of(CueProposalKind::Breakdown)[0].position_s, 56));
    assert!(near(of(CueProposalKind::MixOut)[0].position_s, 88));
    let looped = of(CueProposalKind::Loop);
    assert_eq!(looped.len(), 1, "{:?}", result.cues);
    assert!(near(looped[0].position_s, 104));
    assert!(near(looped[0].end_s.expect("a loop end"), 112));

    // Every cue sits on an upward zero-crossing of the mix.
    for cue in &result.cues {
        let index = (cue.position_s * RATE).round() as usize;
        assert!(
            samples[index - 1] <= 0.0 && samples[index] > 0.0,
            "{cue:?} is not on an upward zero-crossing"
        );
    }
    assert!(!result.edges.beatless_intro && !result.edges.beatless_outro);
    assert!(!result.edges.cold_vocal_intro && !result.edges.sustained_bass_outro);
}

//! Pitch and harmony between two decks: how far each sounds from concert pitch, whether two
//! decks beat against each other a quarter-tone apart, and how well two chords sit together.
//!
//! Chords are compared as Bernardes, Davies and Guedes' tonal interval vectors ("A multi-level
//! tonal interval space for modelling pitch relatedness and musical consonance", JNMR 2016).
//! Plain chroma similarity treats all 12 pitch classes as unrelated, so C major looks hardly
//! closer to G major than to C# major. The vector's components weigh fifths, thirds and the
//! other intervals by how consonant they sound.

use crate::key::Key;

pub const PITCH_CLASSES: usize = 12;

/// Two decks further apart than this, after whole semitones are taken out, beat audibly.
pub const QUARTER_TONE_CENTS: f64 = 25.0;

/// How far a deck sounds from concert pitch (A4 = 440 Hz), in cents. `tuning_cents` is the
/// track's own offset; with keylock off, playing it faster than its native tempo raises it.
pub fn delta_cents(tuning_cents: f64, keylock: bool, bpm_play: f64, bpm_native: f64) -> f64 {
    if keylock || bpm_play <= 0.0 || bpm_native <= 0.0 {
        tuning_cents
    } else {
        tuning_cents + 1_200.0 * (bpm_play / bpm_native).log2()
    }
}

/// Cents folded into `[-50, 50)`, the offset left once whole semitones are taken out.
pub fn wrap_cents(cents: f64) -> f64 {
    (cents + 50.0).rem_euclid(100.0) - 50.0
}

/// Whether deck B sits a quarter-tone or more from deck A, given each deck's `delta_cents`.
/// Keylock, or a pitch change that brings both near the same semitone, clears it.
pub fn tuning_clash(delta_a: f64, delta_b: f64) -> bool {
    wrap_cents(delta_b - delta_a).abs() > QUARTER_TONE_CENTS
}

/// Whole semitones deck B sounds above deck A, given each deck's `delta_cents`.
pub fn semitone_shift(delta_a: f64, delta_b: f64) -> i32 {
    ((delta_b - delta_a) / 100.0).round() as i32
}

/// The key a deck sounds in, once its pitch change is rounded to whole semitones. A 1A track
/// played 5.8% fast with keylock off sounds in 8A.
pub fn sounding_key(key: Key, delta_cents: f64) -> Key {
    key.transposed(semitone_shift(0.0, delta_cents))
}

/// Energy per pitch class, from C at index 0 to B at index 11.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Chroma(pub [f64; PITCH_CLASSES]);

impl Chroma {
    /// The same chroma moved up by `semitones`, or down when it is negative.
    pub fn rotated(&self, semitones: i32) -> Chroma {
        let mut out = [0.0; PITCH_CLASSES];
        for (pitch_class, energy) in self.0.iter().enumerate() {
            let to = (pitch_class as i32 + semitones).rem_euclid(PITCH_CLASSES as i32);
            out[to as usize] = *energy;
        }
        Chroma(out)
    }

    /// Scaled to sum to 1, or `None` when there is no energy.
    pub fn normalised(&self) -> Option<Chroma> {
        let total: f64 = self.0.iter().map(|energy| energy.abs()).sum();
        (total > 0.0).then(|| Chroma(self.0.map(|energy| energy.abs() / total)))
    }

    /// Both chromas sounding together, each normalised first so a loud deck does not drown the
    /// other.
    pub fn mixed_with(&self, other: &Chroma) -> Chroma {
        let a = self.normalised().unwrap_or_default();
        let b = other.normalised().unwrap_or_default();
        Chroma(std::array::from_fn(|n| a.0[n] + b.0[n]))
    }
}

/// Bernardes' consonance weights for interval classes 1 to 6.
pub const TIV_WEIGHTS: [f64; 6] = [3.0, 8.0, 11.5, 15.0, 14.5, 7.5];

/// Bernardes' six-component complex tonal interval vector of a normalised chroma:
/// `T(k) = w[k] * sum_n c[n] * exp(-i 2 pi k n / 12)` for `k` in 1 to 6.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TonalIntervalVector {
    pub re: [f64; 6],
    pub im: [f64; 6],
}

impl TonalIntervalVector {
    /// The vector of `chroma`. Silence gives the zero vector.
    pub fn of(chroma: &Chroma) -> Self {
        let Some(chroma) = chroma.normalised() else {
            return Self::default();
        };
        let mut vector = Self::default();
        for (k, weight) in TIV_WEIGHTS.iter().enumerate() {
            let step = std::f64::consts::TAU * (k + 1) as f64 / PITCH_CLASSES as f64;
            for (n, energy) in chroma.0.iter().enumerate() {
                let angle = step * n as f64;
                vector.re[k] += weight * energy * angle.cos();
                vector.im[k] -= weight * energy * angle.sin();
            }
        }
        vector
    }

    pub fn norm(&self) -> f64 {
        self.re
            .iter()
            .chain(&self.im)
            .map(|part| part * part)
            .sum::<f64>()
            .sqrt()
    }

    /// Euclidean distance in tonal interval space. Small for chords a fifth or a shared third
    /// apart, large for chords a semitone apart.
    pub fn distance(&self, other: &Self) -> f64 {
        let mut sum = 0.0;
        for k in 0..6 {
            sum += (self.re[k] - other.re[k]).powi(2) + (self.im[k] - other.im[k]).powi(2);
        }
        sum.sqrt()
    }
}

/// How dissonant two chromas are when they sound together, from 0 for a single pitch class
/// towards 1 for a cluster that spreads evenly: `D_AB = 1 - ||T(c_A + c_B)|| / ||w||`. Two
/// tracks that share a key label can still clash here if their chords at that moment do not.
pub fn dissonance(a: &Chroma, b: &Chroma) -> f64 {
    let weights = TIV_WEIGHTS
        .iter()
        .map(|weight| weight * weight)
        .sum::<f64>()
        .sqrt();
    1.0 - TonalIntervalVector::of(&a.mixed_with(b)).norm() / weights
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(pitch_classes: &[usize]) -> Chroma {
        let mut chroma = Chroma::default();
        for pitch_class in pitch_classes {
            chroma.0[*pitch_class] = 1.0;
        }
        chroma
    }

    #[test]
    fn keylock_holds_the_track_at_its_own_tuning() {
        assert_eq!(delta_cents(-25.0, true, 126.0, 124.2), -25.0);
        let faster = delta_cents(0.0, false, 128.0 * 1.03, 128.0);
        assert!((faster - 51.17).abs() < 0.01, "{faster}");
    }

    #[test]
    fn a_three_percent_push_without_keylock_clashes() {
        let a = delta_cents(0.0, false, 128.0, 128.0);
        let b = delta_cents(0.0, false, 128.0 * 1.03, 128.0);
        assert!(tuning_clash(a, b));
        assert!(!tuning_clash(
            a,
            delta_cents(0.0, true, 128.0 * 1.03, 128.0)
        ));
    }

    #[test]
    fn two_rips_fifty_cents_apart_clash_with_keylock_on() {
        assert!(tuning_clash(30.0, -20.0));
        assert!(!tuning_clash(10.0, -10.0));
    }

    #[test]
    fn pitching_a_flat_rip_up_brings_it_onto_concert_pitch() {
        let b = delta_cents(-25.0, false, 126.0, 124.2);
        assert!(b.abs() < 0.2, "{b}");
        assert!(!tuning_clash(0.0, b));
    }

    #[test]
    fn a_track_pushed_five_point_eight_percent_sounds_a_semitone_up() {
        let pushed = delta_cents(0.0, false, 124.0 * 1.058, 124.0);
        assert!((pushed - 97.6).abs() < 0.1, "{pushed}");
        let key: Key = "1A".parse().expect("key");
        assert_eq!(sounding_key(key, pushed).camelot(), "8A");
        assert_eq!(sounding_key(key, delta_cents(0.0, true, 131.2, 124.0)), key);
    }

    #[test]
    fn cents_wrap_into_half_a_semitone_either_way() {
        assert!((wrap_cents(51.2) + 48.8).abs() < 1e-9);
        assert!((wrap_cents(-130.0) + 30.0).abs() < 1e-9);
        assert!((wrap_cents(20.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn rotating_chroma_moves_every_pitch_class() {
        let g_sharp_minor = chord(&[8, 11, 3]);
        assert_eq!(g_sharp_minor.rotated(1), chord(&[9, 0, 4]));
        assert_eq!(g_sharp_minor.rotated(-11), chord(&[9, 0, 4]));
    }

    #[test]
    fn a_fifth_is_closer_than_a_semitone_in_tonal_interval_space() {
        let c_major = TonalIntervalVector::of(&chord(&[0, 4, 7]));
        let g_major = TonalIntervalVector::of(&chord(&[7, 11, 2]));
        let c_sharp_major = TonalIntervalVector::of(&chord(&[1, 5, 8]));
        assert!(c_major.distance(&g_major) < c_major.distance(&c_sharp_major));
        assert!(c_major.distance(&c_major) < 1e-12);
    }

    #[test]
    fn a_single_note_has_the_full_weight_and_no_dissonance() {
        let note = chord(&[9]);
        let norm = TonalIntervalVector::of(&note).norm();
        let weights = TIV_WEIGHTS.iter().map(|w| w * w).sum::<f64>().sqrt();
        assert!((norm - weights).abs() < 1e-9);
        assert!(dissonance(&note, &note).abs() < 1e-9);
    }

    #[test]
    fn a_semitone_cluster_is_more_dissonant_than_a_consonant_pair() {
        let a_minor = chord(&[9, 0, 4]);
        let consonant = dissonance(&a_minor, &chord(&[0, 4, 7]));
        let cluster = dissonance(&a_minor, &chord(&[10, 1, 5]));
        assert!(cluster > consonant + 0.1, "{cluster} vs {consonant}");
        assert!((0.0..=1.0).contains(&cluster));
    }

    #[test]
    fn silence_has_the_zero_vector() {
        assert_eq!(TonalIntervalVector::of(&Chroma::default()).norm(), 0.0);
    }
}

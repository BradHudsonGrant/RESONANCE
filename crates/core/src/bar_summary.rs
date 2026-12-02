//! A fixed 48-byte summary of each bar, aligned to the downbeat grid, and the track-level energy
//! and traits read from it.
//!
//! Scalar columns are too coarse to tell where two tracks fit together, and frame-level
//! spectrograms are too large to keep for a whole library. One summary per bar sits between the
//! two: a six-minute track at 128 BPM has 192 bars, which take 9,216 bytes
//! (`docs/transition-analysis.md`, "Bar-synchronous feature matrix").

use crate::harmony::PITCH_CLASSES;

pub const BAR_SUMMARY_BYTES: usize = 48;
/// Sixteenth-note steps in a 4/4 bar.
pub const STEPS: usize = 16;
pub const BEATS_PER_BAR: usize = 4;

/// The three percussive bands of the drum step grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumBand {
    /// Kicks, under 150 Hz.
    Low,
    /// Snares and claps, 150 Hz to 2.5 kHz.
    Mid,
    /// Hats and shakers, over 2.5 kHz.
    High,
}

impl DrumBand {
    pub const ALL: [DrumBand; 3] = [DrumBand::Low, DrumBand::Mid, DrumBand::High];

    const fn offset(self) -> usize {
        match self {
            Self::Low => 0,
            Self::Mid => 4,
            Self::High => 8,
        }
    }
}

/// The six loudness bands, from sub to air.
pub const BAND_EDGES_HZ: [(f64, f64); 6] = [
    (20.0, 60.0),
    (60.0, 150.0),
    (150.0, 400.0),
    (400.0, 1_000.0),
    (1_000.0, 4_000.0),
    (4_000.0, 16_000.0),
];

/// What a phrase is doing. Stored in the bar summary once phrase detection has run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionRole {
    Intro,
    Buildup,
    Drop,
    Breakdown,
    Cooldown,
    Outro,
}

impl SectionRole {
    pub const fn byte(self) -> u8 {
        match self {
            Self::Intro => 0,
            Self::Buildup => 1,
            Self::Drop => 2,
            Self::Breakdown => 3,
            Self::Cooldown => 4,
            Self::Outro => 5,
        }
    }

    pub const ALL: [SectionRole; 6] = [
        Self::Intro,
        Self::Buildup,
        Self::Drop,
        Self::Breakdown,
        Self::Cooldown,
        Self::Outro,
    ];

    /// The name stored in `phrase_auto` and `phrase_user`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Buildup => "buildup",
            Self::Drop => "drop",
            Self::Breakdown => "breakdown",
            Self::Cooldown => "cooldown",
            Self::Outro => "outro",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.name() == name)
    }

    /// `None` for [`SECTION_UNKNOWN`] or any other byte.
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Intro),
            1 => Some(Self::Buildup),
            2 => Some(Self::Drop),
            3 => Some(Self::Breakdown),
            4 => Some(Self::Cooldown),
            5 => Some(Self::Outro),
            _ => None,
        }
    }
}

/// The section byte of a bar that phrase detection has not reached.
pub const SECTION_UNKNOWN: u8 = u8::MAX;

/// One bar. The field order is the byte layout, and `to_bytes` writes it explicitly in
/// little-endian order so a stored summary reads the same on any machine.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarSummary {
    /// Harmonic energy per pitch class above 200 Hz, tuning-corrected, summing to about 255.
    pub hpcp_chroma: [u8; PITCH_CLASSES],
    /// 16 steps by 3 bands by 2 bits: bytes 0 to 3 are the low band, 4 to 7 the mid, 8 to 11 the
    /// high. Step `s` of a band is bits `2 * (s % 4)` of its byte `s / 4`.
    pub drum_grid_16: [u8; 12],
    /// Level in each of [`BAND_EDGES_HZ`], in half-decibel steps from -96 dBFS.
    pub band_energy_db: [u8; 6],
    pub harmonic_ratio: u8,
    pub percussive_ratio: u8,
    /// How likely a voice is singing, from 0 to 255.
    pub vocal_activity: u8,
    /// The share of the bar where 30 to 150 Hz stays within 12 dB of its peak: low for a short
    /// kick, high for a held 808 or rumble.
    pub sub_bass_duty: u8,
    /// The strongest fundamental under 150 Hz in cents above C0, or 0 when there is none.
    pub sub_bass_f0_cents: u16,
    /// Peak to RMS under 150 Hz in eighths of a decibel.
    pub kick_crest_db: u8,
    /// How long the kick takes to fall 10 dB, in 2 ms steps.
    pub kick_decay_ms: u8,
    /// Where the off-beat sixteenths land in the beat; see [`swing_byte`].
    pub swing_ratio: u8,
    pub lhl_syncopation: u8,
    /// Side over mid plus side energy.
    pub stereo_width: u8,
    /// The quiet floor between hits over the loudest moment.
    pub reverb_tail_ratio: u8,
    pub tension_score: u8,
    pub novelty_score: u8,
    /// A [`SectionRole`] byte, or [`SECTION_UNKNOWN`].
    pub section_role: u8,
    pub section_confidence: u8,
    pub local_bpm_x100: u16,
}

const _: () = assert!(std::mem::size_of::<BarSummary>() == BAR_SUMMARY_BYTES);

impl BarSummary {
    /// A silent bar with no section yet.
    pub const EMPTY: BarSummary = BarSummary {
        hpcp_chroma: [0; PITCH_CLASSES],
        drum_grid_16: [0; 12],
        band_energy_db: [0; 6],
        harmonic_ratio: 0,
        percussive_ratio: 0,
        vocal_activity: 0,
        sub_bass_duty: 0,
        sub_bass_f0_cents: 0,
        kick_crest_db: 0,
        kick_decay_ms: 0,
        swing_ratio: STRAIGHT_SWING_BYTE,
        lhl_syncopation: 0,
        stereo_width: 0,
        reverb_tail_ratio: 0,
        tension_score: 0,
        novelty_score: 0,
        section_role: SECTION_UNKNOWN,
        section_confidence: 0,
        local_bpm_x100: 0,
    };

    pub fn to_bytes(&self) -> [u8; BAR_SUMMARY_BYTES] {
        let mut out = [0; BAR_SUMMARY_BYTES];
        out[0..12].copy_from_slice(&self.hpcp_chroma);
        out[12..24].copy_from_slice(&self.drum_grid_16);
        out[24..30].copy_from_slice(&self.band_energy_db);
        out[30] = self.harmonic_ratio;
        out[31] = self.percussive_ratio;
        out[32] = self.vocal_activity;
        out[33] = self.sub_bass_duty;
        out[34..36].copy_from_slice(&self.sub_bass_f0_cents.to_le_bytes());
        out[36] = self.kick_crest_db;
        out[37] = self.kick_decay_ms;
        out[38] = self.swing_ratio;
        out[39] = self.lhl_syncopation;
        out[40] = self.stereo_width;
        out[41] = self.reverb_tail_ratio;
        out[42] = self.tension_score;
        out[43] = self.novelty_score;
        out[44] = self.section_role;
        out[45] = self.section_confidence;
        out[46..48].copy_from_slice(&self.local_bpm_x100.to_le_bytes());
        out
    }

    pub fn from_bytes(bytes: &[u8; BAR_SUMMARY_BYTES]) -> Self {
        let mut chroma = [0; PITCH_CLASSES];
        chroma.copy_from_slice(&bytes[0..12]);
        let mut grid = [0; 12];
        grid.copy_from_slice(&bytes[12..24]);
        let mut bands = [0; 6];
        bands.copy_from_slice(&bytes[24..30]);
        Self {
            hpcp_chroma: chroma,
            drum_grid_16: grid,
            band_energy_db: bands,
            harmonic_ratio: bytes[30],
            percussive_ratio: bytes[31],
            vocal_activity: bytes[32],
            sub_bass_duty: bytes[33],
            sub_bass_f0_cents: u16::from_le_bytes([bytes[34], bytes[35]]),
            kick_crest_db: bytes[36],
            kick_decay_ms: bytes[37],
            swing_ratio: bytes[38],
            lhl_syncopation: bytes[39],
            stereo_width: bytes[40],
            reverb_tail_ratio: bytes[41],
            tension_score: bytes[42],
            novelty_score: bytes[43],
            section_role: bytes[44],
            section_confidence: bytes[45],
            local_bpm_x100: u16::from_le_bytes([bytes[46], bytes[47]]),
        }
    }

    /// The 2-bit level, 0 to 3, of `step` in `band`.
    pub fn drum_step(&self, band: DrumBand, step: usize) -> u8 {
        let byte = self.drum_grid_16[band.offset() + step / 4];
        (byte >> (2 * (step % 4))) & 0b11
    }

    pub fn set_drum_step(&mut self, band: DrumBand, step: usize, level: u8) {
        let byte = &mut self.drum_grid_16[band.offset() + step / 4];
        let shift = 2 * (step % 4);
        *byte = (*byte & !(0b11 << shift)) | ((level.min(3)) << shift);
    }

    pub fn band_db(&self, band: usize) -> f64 {
        f64::from(self.band_energy_db[band]) / 2.0 - 96.0
    }

    pub fn swing_phase(&self) -> f64 {
        SWING_LOW + f64::from(self.swing_ratio) / 255.0 * SWING_SPAN
    }

    pub fn local_bpm(&self) -> f64 {
        f64::from(self.local_bpm_x100) / 100.0
    }
}

/// Bars packed back to back, for a BLOB column.
pub fn encode_bars(bars: &[BarSummary]) -> Vec<u8> {
    bars.iter().flat_map(BarSummary::to_bytes).collect()
}

/// `None` when the bytes are not a whole number of bars.
pub fn decode_bars(bytes: &[u8]) -> Option<Vec<BarSummary>> {
    let (chunks, rest) = bytes.as_chunks::<BAR_SUMMARY_BYTES>();
    rest.is_empty()
        .then(|| chunks.iter().map(BarSummary::from_bytes).collect())
}

/// A value from 0 to 1 as a byte.
pub fn unit_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn unit_value(byte: u8) -> f64 {
    f64::from(byte) / 255.0
}

pub fn band_db_byte(db: f64) -> u8 {
    ((db + 96.0) * 2.0).round().clamp(0.0, 255.0) as u8
}

const SWING_LOW: f64 = 0.15;
const SWING_SPAN: f64 = 0.25;
/// Straight sixteenths, a quarter of the way through the beat.
pub const STRAIGHT_SWING_BYTE: u8 = 102;

/// Where the off-beat sixteenth lands as a share of the beat, from 0.15 to 0.40, as a byte.
/// Straight is 0.25; a swung groove sits nearer 0.29.
pub fn swing_byte(phase: f64) -> u8 {
    ((phase - SWING_LOW) / SWING_SPAN * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8
}

pub fn crest_byte(db: f64) -> u8 {
    (db * 8.0).round().clamp(0.0, 255.0) as u8
}

pub fn decay_byte(ms: f64) -> u8 {
    (ms / 2.0).round().clamp(0.0, 255.0) as u8
}

/// C0 in hertz, where the sub-bass fundamental is counted from.
pub const C0_HZ: f64 = 16.351_597_831_287_414;

pub fn sub_f0_cents(hz: f64) -> u16 {
    (1_200.0 * (hz / C0_HZ).log2())
        .round()
        .clamp(1.0, f64::from(u16::MAX)) as u16
}

pub fn bpm_x100(bpm: f64) -> u16 {
    (bpm * 100.0).round().clamp(0.0, f64::from(u16::MAX)) as u16
}

/// Longuet-Higgins and Lee's metrical weights for the sixteenths of a 4/4 bar.
pub const LHL_WEIGHTS: [i32; STEPS] = [
    0, -4, -3, -4, -2, -4, -3, -4, -1, -4, -3, -4, -2, -4, -3, -4,
];

/// Fitch and Rosenfeld's LHL syncopation of one bar of onsets. A note on a weak step followed by
/// silence on a stronger step before the next note adds the difference in weight. The bar is
/// taken to repeat, so a note late in the bar is followed by the next bar's start.
pub fn lhl_syncopation(onsets: &[bool; STEPS]) -> u32 {
    if !onsets.iter().any(|onset| *onset) {
        return 0;
    }
    let mut score = 0;
    for (step, _) in onsets.iter().enumerate().filter(|(_, onset)| **onset) {
        let strongest_rest = (1..STEPS)
            .map(|ahead| (step + ahead) % STEPS)
            .take_while(|next| !onsets[*next])
            .map(|rest| LHL_WEIGHTS[rest])
            .max();
        if let Some(rest) = strongest_rest
            && rest > LHL_WEIGHTS[step]
        {
            score += (rest - LHL_WEIGHTS[step]) as u32;
        }
    }
    score
}

/// How tense a bar sounds, from 0 to 1, from four signs a buildup gives while its loudness
/// falls: the spectral centroid rising, the low end dropping out under a full top end, hits
/// coming faster, and the harmony turning dissonant. Each part runs from 0 to 1.
pub fn tension(centroid_rise: f64, low_dropout: f64, onset_rise: f64, dissonance: f64) -> f64 {
    [centroid_rise, low_dropout, onset_rise, dissonance]
        .iter()
        .map(|part| part.clamp(0.0, 1.0))
        .sum::<f64>()
        / 4.0
}

/// Peak to RMS of the master in decibels, under 150 Hz and from 400 Hz to 4 kHz. At matched
/// loudness a limited club master reads low here and a dynamic vinyl rip high.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MasteringCrest {
    pub low_db: f32,
    pub mid_db: f32,
}

/// The five traits the inspector shows, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioTraits {
    pub danceability: f32,
    pub energy: f32,
    pub warmth: f32,
    pub vocal_presence: f32,
    pub groove: f32,
}

/// What a track's bars say about it as a whole.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EnergyProfile {
    /// One energy byte per bar.
    pub curve: Vec<u8>,
    pub traits: AudioTraits,
    pub crest: MasteringCrest,
}

/// Loudness from -45 to -5 dBFS spans the energy scale.
const ENERGY_DB: (f64, f64) = (-45.0, -5.0);

fn power(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1e-12).log10()
}

fn steps_hit(bar: &BarSummary, bands: &[DrumBand], min_level: u8) -> usize {
    bands
        .iter()
        .map(|band| {
            (0..STEPS)
                .filter(|step| bar.drum_step(*band, *step) >= min_level)
                .count()
        })
        .sum()
}

/// A bar's energy, from 0 to 1: mostly its loudness, then how many steps carry a hit, then how
/// much of it sits above 1 kHz.
pub fn bar_energy(bar: &BarSummary) -> f64 {
    let bands: Vec<f64> = (0..6).map(|band| power(bar.band_db(band))).collect();
    let total = bands.iter().sum::<f64>();
    let loudness = (db(total) - ENERGY_DB.0) / (ENERGY_DB.1 - ENERGY_DB.0);
    let density = steps_hit(bar, &DrumBand::ALL, 1) as f64 / (3 * STEPS) as f64;
    let brightness = if total > 0.0 {
        (bands[4] + bands[5]) / total / 0.4
    } else {
        0.0
    };
    0.6 * loudness.clamp(0.0, 1.0) + 0.25 * density + 0.15 * brightness.clamp(0.0, 1.0)
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0usize), |(sum, count), value| {
        (sum + value, count + 1)
    });
    if count == 0 { 0.0 } else { sum / count as f64 }
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some(values[values.len() / 2])
}

/// How well a tempo suits dancing: full marks from 115 to 135 BPM, none below 70 or above 190.
fn tempo_fit(bpm: f64) -> f64 {
    if bpm < 115.0 {
        ((bpm - 70.0) / 45.0).clamp(0.0, 1.0)
    } else if bpm > 135.0 {
        ((190.0 - bpm) / 55.0).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// The energy curve and the five traits of a track from its bars.
///
/// - Energy is the mean of the louder half of the bars, so a long intro does not drag down a
///   track whose body is full on.
/// - Danceability is how many beats carry a strong low hit, and how close the tempo sits to the
///   dance-floor range.
/// - Warmth weighs 150 Hz to 1 kHz against 1 to 16 kHz, from 12 dB darker to 12 dB brighter.
/// - Vocal presence is the mean vocal activity.
/// - Groove combines syncopation, swing and how busy the snares and hats are.
pub fn energy_profile(bars: &[BarSummary], crest: MasteringCrest) -> EnergyProfile {
    let energies: Vec<f64> = bars.iter().map(bar_energy).collect();
    let curve = energies.iter().map(|energy| unit_byte(*energy)).collect();
    let mut sorted = energies.clone();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let energy = mean(sorted.iter().take(sorted.len().div_ceil(2)).copied());

    let pulse = mean(bars.iter().map(|bar| {
        (0..BEATS_PER_BAR)
            .filter(|beat| bar.drum_step(DrumBand::Low, beat * 4) >= 2)
            .count() as f64
            / BEATS_PER_BAR as f64
    }));
    let bpm = median(
        bars.iter()
            .filter(|bar| bar.local_bpm_x100 > 0)
            .map(BarSummary::local_bpm)
            .collect(),
    )
    .unwrap_or(0.0);
    let danceability = 0.7 * pulse + 0.3 * tempo_fit(bpm);

    let warmth = mean(bars.iter().map(|bar| {
        let warm = power(bar.band_db(2)) + power(bar.band_db(3));
        let bright = power(bar.band_db(4)) + power(bar.band_db(5));
        ((db(warm) - db(bright) + 12.0) / 24.0).clamp(0.0, 1.0)
    }));
    let vocal_presence = mean(bars.iter().map(|bar| unit_value(bar.vocal_activity)));
    let groove = mean(bars.iter().map(|bar| {
        let syncopation = (f64::from(bar.lhl_syncopation) / 8.0).min(1.0);
        let swing = ((bar.swing_phase() - 0.25).abs() / 0.04).min(1.0);
        let busy = steps_hit(bar, &[DrumBand::Mid, DrumBand::High], 1) as f64 / (2 * STEPS) as f64;
        0.4 * syncopation + 0.3 * swing + 0.3 * busy
    }));

    EnergyProfile {
        curve,
        traits: AudioTraits {
            danceability: danceability as f32,
            energy: energy as f32,
            warmth: warmth as f32,
            vocal_presence: vocal_presence as f32,
            groove: groove as f32,
        },
        crest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bar() -> BarSummary {
        let mut bar = BarSummary {
            hpcp_chroma: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 189],
            band_energy_db: [10, 20, 30, 40, 50, 60],
            harmonic_ratio: 70,
            percussive_ratio: 185,
            vocal_activity: 200,
            sub_bass_duty: 33,
            sub_bass_f0_cents: 0xA1B2,
            kick_crest_db: 96,
            kick_decay_ms: 75,
            swing_ratio: 140,
            lhl_syncopation: 6,
            stereo_width: 90,
            reverb_tail_ratio: 12,
            tension_score: 210,
            novelty_score: 5,
            section_role: SectionRole::Drop.byte(),
            section_confidence: 222,
            local_bpm_x100: 12_800,
            ..BarSummary::EMPTY
        };
        for step in [0, 4, 8, 12] {
            bar.set_drum_step(DrumBand::Low, step, 3);
        }
        bar.set_drum_step(DrumBand::High, 15, 2);
        bar
    }

    #[test]
    fn a_bar_is_48_bytes_and_round_trips_little_endian() {
        assert_eq!(std::mem::size_of::<BarSummary>(), 48);
        let bar = sample_bar();
        let bytes = bar.to_bytes();
        assert_eq!(&bytes[34..36], &[0xB2, 0xA1]);
        assert_eq!(&bytes[46..48], &12_800u16.to_le_bytes());
        assert_eq!(bytes[44], 2);
        assert_eq!(BarSummary::from_bytes(&bytes), bar);
    }

    #[test]
    fn a_192_bar_track_packs_into_9_kib() {
        let bars = vec![sample_bar(); 192];
        let packed = encode_bars(&bars);
        assert_eq!(packed.len(), 9_216);
        assert_eq!(decode_bars(&packed), Some(bars));
        assert_eq!(decode_bars(&packed[..47]), None);
    }

    #[test]
    fn drum_steps_hold_two_bits_each_without_touching_their_neighbours() {
        let mut bar = BarSummary::EMPTY;
        bar.set_drum_step(DrumBand::Mid, 5, 3);
        bar.set_drum_step(DrumBand::Mid, 6, 1);
        bar.set_drum_step(DrumBand::Mid, 5, 2);
        assert_eq!(bar.drum_step(DrumBand::Mid, 5), 2);
        assert_eq!(bar.drum_step(DrumBand::Mid, 6), 1);
        assert_eq!(bar.drum_step(DrumBand::Mid, 4), 0);
        assert_eq!(bar.drum_step(DrumBand::Low, 5), 0);
        assert_eq!(bar.drum_grid_16[5], 0b0001_1000);
    }

    #[test]
    fn straight_sixteenths_sit_at_byte_102() {
        assert_eq!(swing_byte(0.25), STRAIGHT_SWING_BYTE);
        let bar = BarSummary {
            swing_ratio: swing_byte(0.287),
            ..BarSummary::EMPTY
        };
        assert!((bar.swing_phase() - 0.287).abs() < 0.001);
    }

    #[test]
    fn four_on_the_floor_is_not_syncopated_and_a_broken_beat_is() {
        let pattern = |steps: &[usize]| {
            let mut onsets = [false; STEPS];
            for step in steps {
                onsets[*step] = true;
            }
            onsets
        };
        assert_eq!(lhl_syncopation(&pattern(&[0, 4, 8, 12])), 0);
        assert_eq!(lhl_syncopation(&pattern(&[0, 2, 4, 6, 8, 10, 12, 14])), 0);
        // A note on the "and" of 2 held over beat 3 counts 1 - (-3).
        assert_eq!(lhl_syncopation(&pattern(&[0, 6])), 2);
        assert!(lhl_syncopation(&pattern(&[0, 3, 6, 10, 13])) >= 4);
        assert_eq!(lhl_syncopation(&[false; STEPS]), 0);
    }

    #[test]
    fn sub_bass_fundamentals_count_cents_from_c0() {
        assert_eq!(sub_f0_cents(C0_HZ * 4.0), 2_400);
        assert_eq!(sub_f0_cents(55.0), 2_100);
    }

    #[test]
    fn loud_busy_bars_score_more_energy_than_a_quiet_pad() {
        let mut loud = sample_bar();
        loud.band_energy_db = [band_db_byte(-12.0); 6];
        let quiet = BarSummary {
            band_energy_db: [band_db_byte(-50.0); 6],
            ..BarSummary::EMPTY
        };
        assert!(bar_energy(&loud) > 0.6);
        assert!(bar_energy(&quiet) < 0.2);
        let profile = energy_profile(&[quiet, loud, loud, quiet], MasteringCrest::default());
        assert_eq!(profile.curve.len(), 4);
        assert!(profile.curve[1] > profile.curve[0]);
        assert!((profile.traits.energy - bar_energy(&loud) as f32).abs() < 1e-6);
        assert!((profile.traits.danceability - 0.65).abs() < 1e-6);
    }
}

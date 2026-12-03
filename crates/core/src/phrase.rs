//! Phrase roles and the cues a DJ would set, read from a track's bar summaries.
//!
//! Club tracks are built from energy functions rather than verses and choruses: intro, buildup,
//! drop, breakdown, cooldown and outro. A boundary in techno or progressive often brings no jump
//! in loudness, only a new part, so novelty is read on four channels at once: the low end under
//! 150 Hz (level and how long it holds), the harmony as a tonal interval vector, the drum step
//! grid, and the voice. Foote's checkerboard kernel over each channel's bar-to-bar similarity
//! peaks where the bars before and after a point agree among themselves but not with each other.
//!
//! A semi-Markov dynamic programme then splits the track into phrases and names each one in a
//! single pass. It prefers phrases of 8, 16 and 32 bars counted from the first drop, boundaries
//! on novelty peaks, at the first drop and where the kick stops for good, and the order a club
//! track follows: a buildup leads into a drop, a breakdown follows one (`docs/transition-analysis.md`,
//! "Phrase roles and conditional transition styles").

use crate::bar_summary::{
    BEATS_PER_BAR, BarSummary, DrumBand, STEPS, SectionRole, bar_energy, unit_byte, unit_value,
};
use crate::harmony::{Chroma, TIV_WEIGHTS, TonalIntervalVector};

/// Foote kernel widths in bars. Each looks half its width either side of a boundary.
pub const KERNEL_BARS: [usize; 2] = [8, 16];
/// The longest phrase the programme considers.
pub const MAX_PHRASE_BARS: usize = 64;
/// Phrases run last on a recording, so a run under this name means every analyser has been
/// through it.
pub const ANALYSER_NAME: &str = "phrases";
/// Bars of the low end below a drop's level that still count as part of it.
const LOW_RANGE_DB: f64 = 12.0;
/// A drop is full when its low end and kick reach these shares.
const FULL: f64 = 0.75;
/// A drop starts where the low end and kick stay full for this many bars.
const FULL_RUN_BARS: usize = 4;
/// Groove and bass are in once the low end is within 3 dB of the drops' median.
const GROOVE_IN_DB: f64 = 3.0;
const MIX_OUT_BARS: usize = 16;
const MIX_OUT_COLD_BARS: usize = 32;
/// An outro shorter than this, or a track that ends cold, gets a loop candidate.
const SHORT_OUTRO_BARS: usize = 16;
const LOOP_BARS: [usize; 2] = [8, 4];
const LOOP_PERCUSSIVE: f64 = 0.55;
const LOOP_VOCAL: f64 = 0.20;
/// How alike a loop's first and last bars must be, on drums and harmony, to repeat cleanly.
const LOOP_SEAM: f64 = 0.8;
/// A bar with vocal activity this high opens cold.
const COLD_VOCAL: f64 = 0.5;
const SUSTAINED_DUTY: f64 = 0.6;
/// Harmony counts only in bars at least this harmonic. In a drum bar the chroma is the hats'
/// noise.
const PITCHED_SHARE: f64 = 0.25;
const EDGE_BARS: usize = 4;

/// Costs in the programme, against a per-bar role cost that runs from about 0 to 2.
const PHRASE_COST: f64 = 1.0;
const NOVELTY_WEIGHT: f64 = 4.0;
const ANCHOR_BONUS: f64 = 2.0;
const OFF_PHASE_COST: f64 = 1.0;
const SAME_ROLE_COST: f64 = 0.5;
const NO_DROP_COST: f64 = 2.0;

const SETTINGS: &str = concat!(
    "novelty low/tiv/drums/vocal foote 8,16 bars; low range 12dB full 0.75 run 4;",
    "lengths 8/16/32 free 4/24/48/64 0.5 x4 1 else 2; phrase 1 novelty 4 anchor 2 phase 1 same 0.5;",
    "groove -3dB; mix-out 16/32; loop 8/4 under 16 percussive 0.55 vocal 0.2 seam 0.8;",
    "edges 4 bars cold vocal 0.5 duty 0.6; harmony from 0.25 harmonic"
);

/// What the settings above hash to, for the analysis cache key.
pub fn settings() -> &'static str {
    SETTINGS
}

/// One phrase, in bars from bar 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phrase {
    pub start_bar: usize,
    pub bar_count: usize,
    pub role: SectionRole,
    /// How much better this role fits than the next best one the neighbours allow, 0 to 1.
    pub confidence: f32,
}

impl Phrase {
    pub fn end_bar(&self) -> usize {
        self.start_bar + self.bar_count
    }
}

/// Facts about how a track starts and ends that change how it can be mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhraseEdges {
    /// A voice is singing from bar 1.
    pub cold_vocal_intro: bool,
    /// Bar 1 has no kick.
    pub beatless_intro: bool,
    /// The last bar has no kick.
    pub beatless_outro: bool,
    /// The bass holds through the last bars, so it cannot simply be faded under the next track.
    pub sustained_bass_outro: bool,
}

/// What a proposed cue marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueProposalKind {
    MixIn,
    GrooveIn,
    Breakdown,
    Buildup,
    Drop,
    MixOut,
    Loop,
}

impl CueProposalKind {
    pub const ALL: [CueProposalKind; 7] = [
        Self::MixIn,
        Self::GrooveIn,
        Self::Breakdown,
        Self::Buildup,
        Self::Drop,
        Self::MixOut,
        Self::Loop,
    ];

    /// The name stored in `cue_proposed`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::MixIn => "mix_in",
            Self::GrooveIn => "groove_in",
            Self::Breakdown => "breakdown",
            Self::Buildup => "buildup",
            Self::Drop => "drop",
            Self::MixOut => "mix_out",
            Self::Loop => "loop",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The label a DJ sees. Drops are numbered in order from 1.
    pub fn label(self, drop_number: usize) -> String {
        match self {
            Self::MixIn => "Mix-in".to_owned(),
            Self::GrooveIn => "Groove / Bass in".to_owned(),
            Self::Breakdown => "Breakdown".to_owned(),
            Self::Buildup => "Buildup".to_owned(),
            Self::Drop => format!("Drop {drop_number}"),
            Self::MixOut => "Mix-out".to_owned(),
            Self::Loop => "Loop".to_owned(),
        }
    }
}

/// A cue analysis suggests, on a downbeat. A loop runs `bar_count` bars; a point cue has 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueProposal {
    pub kind: CueProposalKind,
    pub bar: usize,
    pub bar_count: usize,
    pub confidence: f32,
}

/// A proposed cue placed in seconds, as stored. A loop has an end; a point cue has none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProposedCue {
    pub kind: CueProposalKind,
    pub position_s: f64,
    pub end_s: Option<f64>,
    pub confidence: f32,
}

/// A proposal this close to one of the user's cues has been accepted or set by hand already.
pub const SAME_CUE_S: f64 = 0.005;

/// Whether the user has a cue at `position_s` already, in track time.
pub fn already_cued(position_s: f64, user_cues_s: &[f64]) -> bool {
    user_cues_s
        .iter()
        .any(|cue| (cue - position_s).abs() <= SAME_CUE_S)
}

/// What phrase detection stores for a recording: its bars with novelty, role and confidence
/// filled in, its phrases and edges, and its proposed cues in seconds of the decoded audio,
/// earliest first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhraseResult {
    pub bars: Vec<BarSummary>,
    pub phrases: Vec<Phrase>,
    pub edges: PhraseEdges,
    pub cues: Vec<ProposedCue>,
}

/// Phrases, edges and proposed cues for a track.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhraseAnalysis {
    pub phrases: Vec<Phrase>,
    pub edges: PhraseEdges,
    pub cues: Vec<CueProposal>,
}

/// What the rules read from each bar, each from 0 to 1 unless named in decibels.
#[derive(Debug, Clone)]
struct BarReading {
    low_db: f64,
    /// Low end level against the drops and how long it holds.
    low: f64,
    duty: f64,
    /// Share of beats with a strong kick.
    kick: f64,
    energy: f64,
    tension: f64,
    vocal: f64,
    percussive: f64,
    tiv: TonalIntervalVector,
    drums: [f64; 3 * STEPS],
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1e-12).log10()
}

fn percentile(values: impl Iterator<Item = f64>, share: f64) -> Option<f64> {
    let mut values: Vec<f64> = values.collect();
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some(values[((values.len() - 1) as f64 * share).round() as usize])
}

fn kick_share(bar: &BarSummary) -> f64 {
    (0..BEATS_PER_BAR)
        .filter(|beat| bar.drum_step(DrumBand::Low, beat * 4) >= 2)
        .count() as f64
        / BEATS_PER_BAR as f64
}

fn read_bars(bars: &[BarSummary]) -> Vec<BarReading> {
    let low_dbs: Vec<f64> = bars
        .iter()
        .map(|bar| db(10f64.powf(bar.band_db(0) / 10.0) + 10f64.powf(bar.band_db(1) / 10.0)))
        .collect();
    let low_reference = percentile(low_dbs.iter().copied(), 0.9).unwrap_or(0.0);
    let energies: Vec<f64> = bars.iter().map(bar_energy).collect();
    let energy_reference = percentile(energies.iter().copied(), 0.9)
        .unwrap_or(1.0)
        .max(1e-6);
    let tension_reference = bars
        .iter()
        .map(|bar| unit_value(bar.tension_score))
        .fold(0.0, f64::max)
        .max(1e-6);
    bars.iter()
        .zip(low_dbs)
        .zip(energies)
        .map(|((bar, low_db), energy)| {
            let level = ((low_db - low_reference + LOW_RANGE_DB) / LOW_RANGE_DB).clamp(0.0, 1.0);
            let duty = unit_value(bar.sub_bass_duty);
            let mut drums = [0.0; 3 * STEPS];
            for (band_index, band) in DrumBand::ALL.iter().enumerate() {
                for step in 0..STEPS {
                    drums[band_index * STEPS + step] = f64::from(bar.drum_step(*band, step)) / 3.0;
                }
            }
            BarReading {
                low_db,
                low: 0.5 * level + 0.5 * duty * level,
                duty,
                kick: kick_share(bar),
                energy: (energy / energy_reference).clamp(0.0, 1.0),
                tension: unit_value(bar.tension_score) / tension_reference,
                vocal: unit_value(bar.vocal_activity),
                percussive: unit_value(bar.percussive_ratio),
                tiv: if unit_value(bar.harmonic_ratio) >= PITCHED_SHARE {
                    TonalIntervalVector::of(&Chroma(bar.hpcp_chroma.map(f64::from)))
                } else {
                    TonalIntervalVector::default()
                },
                drums,
            }
        })
        .collect()
}

fn tiv_similarity(a: &TonalIntervalVector, b: &TonalIntervalVector) -> f64 {
    let scale = TIV_WEIGHTS.iter().map(|w| w * w).sum::<f64>().sqrt();
    1.0 - (a.distance(b) / scale).min(1.0)
}

fn drum_similarity(a: &[f64], b: &[f64]) -> f64 {
    let dot = a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let norms =
        a.iter().map(|x| x * x).sum::<f64>().sqrt() * b.iter().map(|y| y * y).sum::<f64>().sqrt();
    match (
        norms > 0.0,
        a.iter().any(|x| *x > 0.0) || b.iter().any(|y| *y > 0.0),
    ) {
        (true, _) => dot / norms,
        (false, true) => 0.0,
        (false, false) => 1.0,
    }
}

/// The four novelty channels' similarity between two bars, each from 0 to 1.
fn similarities(a: &BarReading, b: &BarReading) -> [f64; 4] {
    let low = 1.0
        - (((a.low - b.low).powi(2) + (a.duty - b.duty).powi(2)) / 2.0)
            .sqrt()
            .min(1.0);
    [
        low,
        tiv_similarity(&a.tiv, &b.tiv),
        drum_similarity(&a.drums, &b.drums),
        1.0 - (a.vocal - b.vocal).abs(),
    ]
}

/// Checkerboard novelty at the start of each bar, from 0 to 1: the mean over the four channels
/// and both kernel widths of how much more alike the bars are within each side of the boundary
/// than across it. Bar 0 has none.
fn novelty(readings: &[BarReading]) -> Vec<f64> {
    let n = readings.len();
    let mut matrix = vec![[0.0; 4]; n * n];
    for i in 0..n {
        for j in i..n {
            let value = similarities(&readings[i], &readings[j]);
            matrix[i * n + j] = value;
            matrix[j * n + i] = value;
        }
    }
    let mut curve = vec![0.0; n];
    for (boundary, value) in curve.iter_mut().enumerate().skip(1) {
        let mut sum = 0.0;
        for width in KERNEL_BARS {
            let half = width / 2;
            let before = boundary.saturating_sub(half)..boundary;
            let after = boundary..(boundary + half).min(n);
            let mean = |rows: std::ops::Range<usize>, columns: std::ops::Range<usize>| {
                let mut total = [0.0; 4];
                for row in rows.clone() {
                    for column in columns.clone() {
                        for (sum, value) in total.iter_mut().zip(matrix[row * n + column]) {
                            *sum += value;
                        }
                    }
                }
                total.map(|sum| sum / (rows.len() * columns.len()) as f64)
            };
            let first = mean(before.clone(), before.clone());
            let second = mean(after.clone(), after.clone());
            let across = mean(before.clone(), after.clone());
            for channel in 0..4 {
                sum += (first[channel] + second[channel]) / 2.0 - across[channel];
            }
        }
        *value = (sum / (4 * KERNEL_BARS.len()) as f64).max(0.0);
    }
    curve
}

fn is_full(reading: &BarReading) -> bool {
    reading.low >= FULL && reading.kick >= FULL
}

/// The first bar from which the low end and kick stay full for [`FULL_RUN_BARS`].
fn first_drop(readings: &[BarReading]) -> Option<usize> {
    let run = FULL_RUN_BARS.min(readings.len());
    (0..=readings.len().saturating_sub(run))
        .find(|start| readings[*start..*start + run].iter().all(is_full))
}

/// The bar after the last one with a kick, when the track runs on without one.
fn kick_exit(readings: &[BarReading]) -> Option<usize> {
    let last = readings.iter().rposition(|reading| reading.kick >= 0.5)?;
    (last + 1 < readings.len()).then_some(last + 1)
}

fn length_cost(bars: usize, last: bool) -> f64 {
    let cost: f64 = match bars {
        8 | 16 | 32 => 0.0,
        4 | 24 | 48 | 64 => 0.5,
        _ if bars.is_multiple_of(4) => 1.0,
        _ => 2.0,
    };
    if last { cost.min(0.5) } else { cost }
}

/// The cost of each bar playing each role, before the order of roles is considered.
fn role_cost(role: SectionRole, reading: &BarReading) -> f64 {
    let (low, kick, energy, tension) = (reading.low, reading.kick, reading.energy, reading.tension);
    match role {
        SectionRole::Drop => (1.0 - low) + 0.5 * (1.0 - kick) + 0.5 * (1.0 - energy),
        SectionRole::Breakdown => 0.3 + 1.5 * low + 0.6 * kick,
        SectionRole::Buildup => 0.2 + low + (1.0 - tension),
        SectionRole::Intro | SectionRole::Outro => 0.35 + 0.3 * low + 0.3 * energy,
        SectionRole::Cooldown => 0.45 + 0.3 * low + 0.3 * energy,
    }
}

fn may_start(role: SectionRole) -> bool {
    matches!(
        role,
        SectionRole::Intro | SectionRole::Buildup | SectionRole::Drop
    )
}

/// The cost of `to` following `from`, or `None` when club tracks do not run that way.
fn transition(from: SectionRole, to: SectionRole) -> Option<f64> {
    use SectionRole::*;
    let allowed = match from {
        Intro => matches!(to, Intro | Buildup | Drop | Outro),
        Buildup => matches!(to, Buildup | Drop),
        Drop => matches!(to, Drop | Breakdown | Buildup | Cooldown | Outro),
        Breakdown => matches!(to, Breakdown | Buildup | Drop | Outro),
        Cooldown => matches!(to, Cooldown | Breakdown | Buildup | Drop | Outro),
        Outro => matches!(to, Outro),
    };
    if !allowed {
        return None;
    }
    Some(if from == to {
        SAME_ROLE_COST
    } else if from == Intro && to == Outro {
        NO_DROP_COST
    } else {
        0.0
    })
}

fn end_cost(role: SectionRole) -> Option<f64> {
    match role {
        SectionRole::Buildup => None,
        SectionRole::Intro => Some(NO_DROP_COST),
        _ => Some(0.0),
    }
}

const ROLES: usize = SectionRole::ALL.len();

fn role_index(role: SectionRole) -> usize {
    usize::from(role.byte())
}

/// Splits the bars into phrases and names them with the lowest total cost.
fn segment(readings: &[BarReading], novelty: &[f64]) -> Vec<Phrase> {
    let n = readings.len();
    if n == 0 {
        return Vec::new();
    }
    let peak = novelty.iter().copied().fold(0.0, f64::max);
    let anchor = first_drop(readings);
    let exit = kick_exit(readings);
    let phase_origin = anchor.unwrap_or(0);
    let boundary_cost = |bar: usize| {
        if bar == 0 {
            return 0.0;
        }
        let mut cost = PHRASE_COST;
        if peak > 0.0 {
            cost -= NOVELTY_WEIGHT * novelty[bar] / peak;
        }
        if (bar as i64 - phase_origin as i64).rem_euclid(4) != 0 {
            cost += OFF_PHASE_COST;
        }
        if Some(bar) == anchor || Some(bar) == exit {
            cost -= ANCHOR_BONUS;
        }
        cost
    };

    let mut prefix = vec![[0.0; ROLES]; n + 1];
    for (bar, reading) in readings.iter().enumerate() {
        for role in SectionRole::ALL {
            prefix[bar + 1][role_index(role)] =
                prefix[bar][role_index(role)] + role_cost(role, reading);
        }
    }
    let emission = |role: SectionRole, start: usize, end: usize| {
        prefix[end][role_index(role)] - prefix[start][role_index(role)]
    };

    // best[end][role]: the cheapest split of bars 0..end whose last phrase plays `role`, with
    // where that phrase starts and the role before it.
    let mut best = vec![[None::<(f64, usize, Option<SectionRole>)>; ROLES]; n + 1];
    for end in 1..=n {
        for role in SectionRole::ALL {
            let mut chosen: Option<(f64, usize, Option<SectionRole>)> = None;
            let (done, _) = best.split_at(end);
            for (start, before) in done
                .iter()
                .enumerate()
                .skip(end.saturating_sub(MAX_PHRASE_BARS))
            {
                let local = boundary_cost(start)
                    + length_cost(end - start, end == n)
                    + emission(role, start, end);
                let candidates: Vec<(f64, Option<SectionRole>)> = if start == 0 {
                    if may_start(role) {
                        vec![(0.0, None)]
                    } else {
                        Vec::new()
                    }
                } else {
                    SectionRole::ALL
                        .iter()
                        .filter_map(|previous| {
                            let (cost, _, _) = before[role_index(*previous)]?;
                            Some((cost + transition(*previous, role)?, Some(*previous)))
                        })
                        .collect()
                };
                for (cost, previous) in candidates {
                    let total = cost + local;
                    if chosen.is_none_or(|(current, _, _)| total < current) {
                        chosen = Some((total, start, previous));
                    }
                }
            }
            best[end][role_index(role)] = chosen;
        }
    }

    let Some((_, mut role)) = SectionRole::ALL
        .iter()
        .filter_map(|role| {
            let (cost, _, _) = best[n][role_index(*role)]?;
            Some((cost + end_cost(*role)?, *role))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
    else {
        return Vec::new();
    };
    let mut phrases = Vec::new();
    let mut end = n;
    while end > 0 {
        let Some((_, start, previous)) = best[end][role_index(role)] else {
            break;
        };
        phrases.push(Phrase {
            start_bar: start,
            bar_count: end - start,
            role,
            confidence: 0.0,
        });
        end = start;
        match previous {
            Some(previous) => role = previous,
            None => break,
        }
    }
    phrases.reverse();
    for index in 0..phrases.len() {
        let previous = index.checked_sub(1).map(|at| phrases[at].role);
        let next = phrases.get(index + 1).map(|phrase| phrase.role);
        let phrase = phrases[index];
        let fits = |role: SectionRole| {
            let after_previous = match previous {
                Some(previous) => transition(previous, role).is_some(),
                None => may_start(role),
            };
            let before_next = match next {
                Some(next) => transition(role, next).is_some(),
                None => end_cost(role).is_some(),
            };
            after_previous && before_next
        };
        let own = emission(phrase.role, phrase.start_bar, phrase.end_bar());
        let margin = SectionRole::ALL
            .iter()
            .filter(|role| **role != phrase.role && fits(**role))
            .map(|role| emission(*role, phrase.start_bar, phrase.end_bar()) - own)
            .fold(f64::INFINITY, f64::min)
            / phrase.bar_count as f64;
        phrases[index].confidence = (margin / 0.5).clamp(0.0, 1.0) as f32;
    }
    phrases
}

fn edges(readings: &[BarReading]) -> PhraseEdges {
    let (Some(first), Some(last)) = (readings.first(), readings.last()) else {
        return PhraseEdges::default();
    };
    let tail = &readings[readings.len().saturating_sub(EDGE_BARS)..];
    let tail_mean =
        |value: fn(&BarReading) -> f64| tail.iter().map(value).sum::<f64>() / tail.len() as f64;
    PhraseEdges {
        cold_vocal_intro: first.vocal >= COLD_VOCAL,
        beatless_intro: first.kick == 0.0,
        beatless_outro: last.kick == 0.0,
        sustained_bass_outro: tail_mean(|reading| reading.duty) >= SUSTAINED_DUTY
            && tail_mean(|reading| reading.low) >= 0.5,
    }
}

fn first_of(phrases: &[Phrase], role: SectionRole) -> Option<&Phrase> {
    phrases.iter().find(|phrase| phrase.role == role)
}

/// Starts of drops that follow something other than a drop.
fn drop_starts(phrases: &[Phrase]) -> Vec<&Phrase> {
    phrases
        .iter()
        .enumerate()
        .filter(|(index, phrase)| {
            phrase.role == SectionRole::Drop
                && (*index == 0 || phrases[index - 1].role != SectionRole::Drop)
        })
        .map(|(_, phrase)| phrase)
        .collect()
}

fn phrase_at(phrases: &[Phrase], bar: usize) -> Option<&Phrase> {
    phrases
        .iter()
        .find(|phrase| (phrase.start_bar..phrase.end_bar()).contains(&bar))
}

/// The latest clean drum loop of 8 bars, or 4 if no 8 fits, on the phrase grid and after the
/// last drop begins: kick and drums only, no voice, and first and last bars alike enough that
/// it repeats without a seam.
fn loop_candidate(
    readings: &[BarReading],
    from_bar: usize,
    phase_origin: usize,
) -> Option<CueProposal> {
    let clean = |reading: &BarReading| {
        reading.percussive >= LOOP_PERCUSSIVE && reading.vocal < LOOP_VOCAL && reading.kick >= 0.5
    };
    for length in LOOP_BARS {
        let starts = (from_bar..=readings.len().saturating_sub(length)).rev();
        for start in starts {
            if (start as i64 - phase_origin as i64).rem_euclid(4) != 0 {
                continue;
            }
            // A track shorter than the loop still yields start 0 from the range above.
            let Some(bars) = readings.get(start..start + length) else {
                continue;
            };
            if !bars.iter().all(clean) {
                continue;
            }
            let (first, last) = (&bars[0], &bars[length - 1]);
            let seam = drum_similarity(&first.drums, &last.drums)
                .min(tiv_similarity(&first.tiv, &last.tiv))
                .min(1.0 - (first.low - last.low).abs());
            if seam >= LOOP_SEAM {
                return Some(CueProposal {
                    kind: CueProposalKind::Loop,
                    bar: start,
                    bar_count: length,
                    confidence: seam as f32,
                });
            }
        }
    }
    None
}

fn proposals(readings: &[BarReading], phrases: &[Phrase]) -> Vec<CueProposal> {
    let n = readings.len();
    if n == 0 {
        return Vec::new();
    }
    let confidence_at =
        |bar: usize| phrase_at(phrases, bar).map_or(0.0, |phrase| phrase.confidence);
    let point = |kind, phrase: &Phrase| CueProposal {
        kind,
        bar: phrase.start_bar,
        bar_count: 0,
        confidence: phrase.confidence,
    };
    let mut cues = vec![CueProposal {
        kind: CueProposalKind::MixIn,
        bar: 0,
        bar_count: 0,
        confidence: 1.0,
    }];
    let drops = drop_starts(phrases);
    let drop_bars: Vec<f64> = phrases
        .iter()
        .filter(|phrase| phrase.role == SectionRole::Drop)
        .flat_map(|phrase| phrase.start_bar..phrase.end_bar())
        .map(|bar| readings[bar].low_db)
        .collect();
    if let Some(drop_low) = percentile(drop_bars.into_iter(), 0.5)
        && let Some(bar) = readings
            .iter()
            .position(|reading| reading.low_db >= drop_low - GROOVE_IN_DB && reading.kick >= 0.5)
        && drops.first().is_none_or(|drop| drop.start_bar != bar)
    {
        cues.push(CueProposal {
            kind: CueProposalKind::GrooveIn,
            bar,
            bar_count: 0,
            confidence: confidence_at(bar),
        });
    }
    if let Some(phrase) = first_of(phrases, SectionRole::Buildup) {
        cues.push(point(CueProposalKind::Buildup, phrase));
    }
    for drop in drops.iter().take(2) {
        cues.push(point(CueProposalKind::Drop, drop));
    }
    if let Some(phrase) = first_of(phrases, SectionRole::Breakdown) {
        cues.push(point(CueProposalKind::Breakdown, phrase));
    }

    let outro = phrases
        .iter()
        .rposition(|phrase| phrase.role != SectionRole::Outro)
        .map_or(0, |last| last + 1);
    let outro_start = phrases.get(outro).map(|phrase| phrase.start_bar);
    let mix_out = match outro_start {
        Some(start) => start.saturating_sub(MIX_OUT_BARS),
        None => n.saturating_sub(MIX_OUT_COLD_BARS),
    };
    cues.push(CueProposal {
        kind: CueProposalKind::MixOut,
        bar: mix_out,
        bar_count: 0,
        confidence: confidence_at(outro_start.unwrap_or(n - 1)),
    });

    let outro_bars = outro_start.map_or(0, |start| n - start);
    let ends_cold = outro_start.is_none() || is_full(&readings[n - 1]);
    if outro_bars < SHORT_OUTRO_BARS || ends_cold {
        let from = drops.last().map_or(0, |drop| drop.start_bar);
        let origin = drops.first().map_or(0, |drop| drop.start_bar);
        cues.extend(loop_candidate(readings, from, origin));
    }
    cues.sort_by_key(|cue| cue.bar);
    cues
}

/// Finds a track's phrases, edges and proposed cues, and writes novelty, section role and
/// section confidence into its bars.
pub fn analyse(bars: &mut [BarSummary]) -> PhraseAnalysis {
    let readings = read_bars(bars);
    let curve = novelty(&readings);
    let peak = curve.iter().copied().fold(0.0, f64::max);
    let phrases = segment(&readings, &curve);
    for (bar, value) in bars.iter_mut().zip(&curve) {
        bar.novelty_score = if peak > 0.0 {
            unit_byte(value / peak)
        } else {
            0
        };
    }
    for phrase in &phrases {
        for bar in &mut bars[phrase.start_bar..phrase.end_bar()] {
            bar.section_role = phrase.role.byte();
            bar.section_confidence = unit_byte(f64::from(phrase.confidence));
        }
    }
    PhraseAnalysis {
        cues: proposals(&readings, &phrases),
        edges: edges(&readings),
        phrases,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar_summary::{SECTION_UNKNOWN, band_db_byte};

    /// A bar with the given low-end level, kick on every beat or none, hats, and a pad chord.
    fn bar(
        low_db: f64,
        duty: f64,
        kick: bool,
        hats: bool,
        chord: bool,
        tension: f64,
    ) -> BarSummary {
        let mut bar = BarSummary {
            band_energy_db: [
                band_db_byte(low_db),
                band_db_byte(low_db),
                band_db_byte(-30.0),
                band_db_byte(if chord { -18.0 } else { -40.0 }),
                band_db_byte(-24.0),
                band_db_byte(if hats { -22.0 } else { -40.0 }),
            ],
            sub_bass_duty: unit_byte(duty),
            percussive_ratio: unit_byte(if chord { 0.4 } else { 0.8 }),
            harmonic_ratio: unit_byte(if chord { 0.6 } else { 0.2 }),
            tension_score: unit_byte(tension),
            ..BarSummary::EMPTY
        };
        if chord {
            bar.hpcp_chroma[9] = 100;
            bar.hpcp_chroma[0] = 80;
            bar.hpcp_chroma[4] = 75;
        }
        for step in 0..STEPS {
            if kick && step % 4 == 0 {
                bar.set_drum_step(DrumBand::Low, step, 3);
            }
            if hats && step % 2 == 0 {
                bar.set_drum_step(DrumBand::High, step, 2);
            }
        }
        bar
    }

    fn structured() -> Vec<BarSummary> {
        let intro = bar(-18.0, 0.2, true, true, false, 0.05);
        let drop = bar(-8.0, 1.0, true, true, true, 0.1);
        let breakdown = bar(-60.0, 0.0, false, false, true, 0.1);
        let outro = intro;
        let mut bars = vec![intro; 16];
        bars.extend(
            (0..8).map(|step| bar(-60.0, 0.0, false, true, false, 0.4 + 0.07 * step as f64)),
        );
        bars.extend(vec![drop; 32]);
        bars.extend(vec![breakdown; 16]);
        bars.extend(vec![drop; 32]);
        bars.extend(vec![outro; 8]);
        bars
    }

    fn spans(analysis: &PhraseAnalysis) -> Vec<(usize, usize, SectionRole)> {
        analysis
            .phrases
            .iter()
            .map(|phrase| (phrase.start_bar, phrase.bar_count, phrase.role))
            .collect()
    }

    #[test]
    fn a_track_shorter_than_a_loop_gets_only_loops_that_fit() {
        for count in 0..=9 {
            let mut bars = vec![bar(-18.0, 0.2, true, true, false, 0.05); count];
            let analysis = analyse(&mut bars);
            assert!(
                analysis
                    .cues
                    .iter()
                    .all(|cue| cue.bar + cue.bar_count <= count),
                "{count} bars: {:?}",
                analysis.cues
            );
        }
    }

    #[test]
    fn a_structured_track_splits_on_its_section_boundaries() {
        let mut bars = structured();
        let analysis = analyse(&mut bars);
        use SectionRole::*;
        assert_eq!(
            spans(&analysis),
            vec![
                (0, 16, Intro),
                (16, 8, Buildup),
                (24, 32, Drop),
                (56, 16, Breakdown),
                (72, 32, Drop),
                (104, 8, Outro),
            ]
        );
        assert!(bars.iter().all(|bar| bar.section_role != SECTION_UNKNOWN));
        assert_eq!(bars[30].section_role, Drop.byte());
        assert!(bars[24].novelty_score > bars[30].novelty_score);
    }

    #[test]
    fn a_short_outro_gets_a_mix_out_and_an_8_bar_loop() {
        let mut bars = structured();
        let analysis = analyse(&mut bars);
        let find = |kind| analysis.cues.iter().filter(move |cue| cue.kind == kind);
        assert_eq!(
            find(CueProposalKind::MixIn).next().map(|cue| cue.bar),
            Some(0)
        );
        let drops: Vec<usize> = find(CueProposalKind::Drop).map(|cue| cue.bar).collect();
        assert_eq!(drops, vec![24, 72]);
        assert_eq!(
            find(CueProposalKind::Buildup).next().map(|cue| cue.bar),
            Some(16)
        );
        assert_eq!(
            find(CueProposalKind::Breakdown).next().map(|cue| cue.bar),
            Some(56)
        );
        assert_eq!(
            find(CueProposalKind::MixOut).next().map(|cue| cue.bar),
            Some(88)
        );
        let looped = find(CueProposalKind::Loop).next().expect("a loop");
        assert_eq!((looped.bar, looped.bar_count), (104, 8));
        assert_eq!(find(CueProposalKind::GrooveIn).count(), 0);
    }

    #[test]
    fn edges_flag_a_cold_vocal_beatless_intro_and_a_held_bass_ending() {
        let mut pad = bar(-60.0, 0.0, false, false, true, 0.0);
        pad.vocal_activity = unit_byte(0.9);
        let drop = bar(-8.0, 1.0, true, true, true, 0.1);
        let mut bars = vec![pad; 16];
        bars.extend(vec![drop; 32]);
        let analysis = analyse(&mut bars);
        assert_eq!(
            analysis.edges,
            PhraseEdges {
                cold_vocal_intro: true,
                beatless_intro: true,
                beatless_outro: false,
                sustained_bass_outro: true,
            }
        );
        // No outro: the track ends cold on its drop, so the mix-out sits 32 bars from the end.
        let mix_out = analysis
            .cues
            .iter()
            .find(|cue| cue.kind == CueProposalKind::MixOut);
        assert_eq!(mix_out.map(|cue| cue.bar), Some(16));
    }

    #[test]
    fn names_round_trip() {
        for kind in CueProposalKind::ALL {
            assert_eq!(CueProposalKind::from_name(kind.name()), Some(kind));
        }
        for role in SectionRole::ALL {
            assert_eq!(SectionRole::from_name(role.name()), Some(role));
        }
        assert_eq!(CueProposalKind::Drop.label(2), "Drop 2");
        assert!(analyse(&mut []).phrases.is_empty());
    }
}

//! How analysis results read to a DJ: the labels on phrases and proposed cues, when an estimate
//! counts as weak, the energy level the table shows, and the few plain notes that say where the
//! analysis should not be trusted or where a track needs care in a mix.

use crate::bar_summary::SectionRole;
use crate::beat_grid::BEATS_PER_BAR;
use crate::phrase::PhraseEdges;

/// An estimate less sure than this is drawn as a weak guess.
pub const LOW_CONFIDENCE_BELOW: f32 = 0.6;
/// A recording tuned this far from A4 = 440 Hz gets a tuning hint next to its key.
pub const TUNING_HINT_CENTS: f32 = 10.0;
/// A tempo that moves this far between the first and last bars is called drifting.
pub const DRIFT_NOTE_BPM: f64 = 0.5;
/// Bars at each end of the track the drift compares.
const DRIFT_BARS: usize = 8;
/// More notes than this stop being read.
pub const MAX_NOTES: usize = 3;
/// The levels the table's energy meter shows.
pub const ENERGY_LEVELS: u8 = 5;

pub fn is_low_confidence(confidence: f32) -> bool {
    confidence < LOW_CONFIDENCE_BELOW
}

/// The track's energy, 0 to 1, as one of the meter's 5 levels. Any analysed track lights at least
/// one bar, so it never reads as unanalysed.
pub fn energy_level(energy: f32) -> u8 {
    let scaled = (energy.clamp(0.0, 1.0) * f32::from(ENERGY_LEVELS)).ceil();
    (scaled as u8).clamp(1, ENERGY_LEVELS)
}

pub fn role_label(role: SectionRole) -> &'static str {
    match role {
        SectionRole::Intro => "Intro",
        SectionRole::Buildup => "Buildup",
        SectionRole::Drop => "Drop",
        SectionRole::Breakdown => "Breakdown",
        SectionRole::Cooldown => "Cooldown",
        SectionRole::Outro => "Outro",
    }
}

/// A phrase as the strip labels it: its role and length in bars, such as `Intro 16`.
pub fn phrase_label(role: SectionRole, bar_count: usize) -> String {
    format!("{} {bar_count}", role_label(role))
}

/// A cue position to a tenth of a second, such as `0:45.5` or `1:02:03.0`.
pub fn cue_time_label(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round() as u64;
    let (whole, tenth) = (tenths / 10, tenths % 10);
    format!("{}.{tenth}", clock(whole))
}

/// A loop's span to the second, such as `3:15 – 3:30`.
pub fn span_label(start_s: f64, end_s: f64) -> String {
    let second = |seconds: f64| clock(seconds.max(0.0).round() as u64);
    format!("{} – {}", second(start_s), second(end_s))
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, secs) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// How far the recording sits from concert pitch, such as `+15 cents`, when it is far enough to
/// matter.
pub fn tuning_hint(cents: f32) -> Option<String> {
    let rounded = cents.round();
    (rounded.abs() >= TUNING_HINT_CENTS).then(|| format!("{rounded:+} cents"))
}

/// Which bar, counting from 1, a time falls in.
pub fn bar_at(bar_starts_s: &[f64], seconds: f64) -> Option<usize> {
    let started = bar_starts_s
        .iter()
        .take_while(|start| **start <= seconds + 1e-6)
        .count();
    (started > 0).then_some(started)
}

/// How much faster the last bars run than the first, in BPM. `None` for a track too short to
/// compare two separate stretches.
pub fn tempo_drift_bpm(beats_s: &[f64], first_downbeat: usize) -> Option<f64> {
    let span = DRIFT_BARS * BEATS_PER_BAR;
    let beats = beats_s.get(first_downbeat..)?;
    if beats.len() < 2 * span + 1 {
        return None;
    }
    let tempo = |from: usize| {
        let seconds = beats[from + span] - beats[from];
        (seconds > 0.0).then(|| 60.0 * span as f64 / seconds)
    };
    Some(tempo(beats.len() - 1 - span)? - tempo(0)?)
}

/// What the notes are drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NoteFacts {
    /// The grid is an estimate weak enough that Prep asks for a check.
    pub grid_needs_check: bool,
    pub tempo_drift_bpm: Option<f64>,
    pub edges: Option<PhraseEdges>,
    /// The bar, from 1, where a loop is proposed to mix out of a cold ending.
    pub outro_loop_bar: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisNote {
    pub text: String,
    /// The analysis itself may be wrong here, rather than the track needing care.
    pub warning: bool,
}

/// At most [`MAX_NOTES`] plain sentences, most important first. A grid that may be wrong comes
/// first because everything else is measured on it; then what changes how the track mixes in,
/// then how it mixes out.
pub fn analysis_notes(facts: &NoteFacts) -> Vec<AnalysisNote> {
    let mut notes = Vec::new();
    let mut note = |text: String, warning: bool| notes.push(AnalysisNote { text, warning });
    if facts.grid_needs_check {
        note("Low grid confidence — check in Prep".to_owned(), true);
    }
    if let Some(drift) = facts
        .tempo_drift_bpm
        .filter(|drift| drift.abs() >= DRIFT_NOTE_BPM)
    {
        note(format!("Drifting tempo ({drift:+.1} BPM)"), false);
    }
    let edges = facts.edges.unwrap_or_default();
    if edges.beatless_intro {
        note("Beatless intro".to_owned(), false);
    }
    if edges.cold_vocal_intro {
        note("Cold vocal from bar 1".to_owned(), false);
    }
    if edges.beatless_outro {
        note(
            match facts.outro_loop_bar {
                Some(bar) => format!("Ends cold, loop offered at bar {bar}"),
                None => "Ends cold".to_owned(),
            },
            false,
        );
    }
    if edges.sustained_bass_outro {
        note("Bass holds to the end".to_owned(), false);
    }
    notes.truncate(MAX_NOTES);
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_levels_cover_one_to_five() {
        assert_eq!(energy_level(0.0), 1);
        assert_eq!(energy_level(0.2), 1);
        assert_eq!(energy_level(0.21), 2);
        assert_eq!(energy_level(0.5), 3);
        assert_eq!(energy_level(1.0), 5);
    }

    #[test]
    fn labels_read_as_a_dj_writes_them() {
        assert_eq!(phrase_label(SectionRole::Intro, 16), "Intro 16");
        assert_eq!(cue_time_label(0.5), "0:00.5");
        assert_eq!(cue_time_label(45.46), "0:45.5");
        assert_eq!(cue_time_label(3723.04), "1:02:03.0");
        assert_eq!(span_label(195.2, 209.8), "3:15 – 3:30");
    }

    #[test]
    fn tuning_hint_only_past_ten_cents() {
        assert_eq!(tuning_hint(9.4), None);
        assert_eq!(tuning_hint(-9.6), Some("-10 cents".to_owned()));
        assert_eq!(tuning_hint(15.2), Some("+15 cents".to_owned()));
    }

    #[test]
    fn bar_at_counts_from_one() {
        let starts = [1.0, 3.0, 5.0];
        assert_eq!(bar_at(&starts, 0.5), None);
        assert_eq!(bar_at(&starts, 1.0), Some(1));
        assert_eq!(bar_at(&starts, 4.0), Some(2));
        assert_eq!(bar_at(&starts, 9.0), Some(3));
    }

    #[test]
    fn drift_compares_first_and_last_bars() {
        let steady: Vec<f64> = (0..200).map(|beat| f64::from(beat) * 0.5).collect();
        assert!(tempo_drift_bpm(&steady, 0).is_some_and(|drift| drift.abs() < 1e-9));
        let mut at = 0.0;
        let rising: Vec<f64> = (0..200)
            .map(|beat| {
                let here = at;
                at += 60.0 / (120.0 + f64::from(beat) * 0.01);
                here
            })
            .collect();
        let drift = tempo_drift_bpm(&rising, 0).unwrap();
        assert!(drift > 1.5 && drift < 2.0, "{drift}");
        assert_eq!(tempo_drift_bpm(&steady[..40], 0), None);
    }

    #[test]
    fn notes_put_the_grid_first_and_stop_at_three() {
        let facts = NoteFacts {
            grid_needs_check: true,
            tempo_drift_bpm: Some(0.84),
            edges: Some(PhraseEdges {
                cold_vocal_intro: true,
                beatless_intro: true,
                beatless_outro: true,
                sustained_bass_outro: true,
            }),
            outro_loop_bar: Some(105),
        };
        let notes = analysis_notes(&facts);
        let texts: Vec<&str> = notes.iter().map(|note| note.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Low grid confidence — check in Prep",
                "Drifting tempo (+0.8 BPM)",
                "Beatless intro"
            ]
        );
        assert!(notes[0].warning);
        assert!(!notes[1].warning);
    }

    #[test]
    fn notes_name_the_loop_on_a_cold_ending() {
        let edges = PhraseEdges {
            beatless_outro: true,
            sustained_bass_outro: true,
            ..PhraseEdges::default()
        };
        let facts = NoteFacts {
            tempo_drift_bpm: Some(0.2),
            edges: Some(edges),
            outro_loop_bar: Some(105),
            ..NoteFacts::default()
        };
        let texts: Vec<String> = analysis_notes(&facts)
            .into_iter()
            .map(|note| note.text)
            .collect();
        assert_eq!(
            texts,
            [
                "Ends cold, loop offered at bar 105",
                "Bass holds to the end"
            ]
        );
        assert!(analysis_notes(&NoteFacts::default()).is_empty());
    }
}

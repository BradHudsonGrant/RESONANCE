//! Analysis results offered for the file's own tags. The analysed BPM, key and energy level
//! become proposals like any online match, from provider [`ANALYSIS_PROVIDER`], and nothing is
//! written until the user accepts them. A value the user set or accepted is never proposed over.

use crate::analysis::{AnalysisProvenance, BeatGrid, KeyReading};
use crate::analysis_display::energy_level;
use crate::beat_grid::fit_tempo;
use crate::key::Key;
use crate::library::TagField;
use crate::staging::Proposal;

/// The provider analysis proposals are stored under.
pub const ANALYSIS_PROVIDER: &str = "analysis";

/// Whether a stored proposal came from analysis rather than an online match. Each source only
/// ever replaces its own pending proposals.
pub fn is_analysis_provider(provider: &str) -> bool {
    provider == ANALYSIS_PROVIDER
}

/// The notation a key is written to the file in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyNotation {
    #[default]
    Camelot,
    OpenKey,
    Musical,
}

impl KeyNotation {
    pub const ALL: [Self; 3] = [Self::Camelot, Self::OpenKey, Self::Musical];

    pub fn name(self) -> &'static str {
        match self {
            Self::Camelot => "camelot",
            Self::OpenKey => "open_key",
            Self::Musical => "musical",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|notation| notation.name() == name)
    }

    pub fn write(self, key: Key) -> String {
        match self {
            Self::Camelot => key.camelot(),
            Self::OpenKey => key.open_key(),
            Self::Musical => key.name().to_owned(),
        }
    }
}

/// The fields the energy level can go in. No tag format has a frame for energy, so it goes in
/// a free-text field the tag writer already fills, where other DJ software shows it.
pub const ENERGY_FIELDS: [TagField; 2] = [TagField::Comment, TagField::Composer];

/// How analysed values are written. Energy is off until the user picks a field for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnalysisTagSettings {
    pub key_notation: KeyNotation,
    /// One of [`ENERGY_FIELDS`], or `None` to leave energy out of the file.
    pub energy_field: Option<TagField>,
}

impl AnalysisTagSettings {
    /// The settings with an energy field that is not one of [`ENERGY_FIELDS`] turned off.
    pub fn checked(self) -> Self {
        Self {
            energy_field: self
                .energy_field
                .filter(|field| ENERGY_FIELDS.contains(field)),
            ..self
        }
    }
}

/// What analysis knows about a track.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnalysedValues {
    /// The track's effective grid: the user's corrected grid, else the automatic one.
    pub grid: Option<(BeatGrid, AnalysisProvenance)>,
    pub key: Option<KeyReading>,
    /// The recording's energy from 0 to 1, and how sure analysis is of it.
    pub energy: Option<(f32, f32)>,
}

/// Two BPM values this close are the same tempo written to one decimal.
const SAME_BPM: f64 = 0.05;
/// A grid whose tempo is a whole number to within this is written as one.
const WHOLE_BPM: f64 = 0.01;

/// The BPM as the tag holds it: a whole number when the grid keeps one constant tempo that is a
/// whole number to 0.01 BPM, otherwise one decimal.
pub fn bpm_tag_value(grid: &BeatGrid) -> String {
    let constant =
        fit_tempo(&grid.beats_s, grid.first_downbeat as usize, &[]).is_none_or(|fit| fit.steady);
    let whole = grid.bpm.round();
    if constant && (grid.bpm - whole).abs() < WHOLE_BPM {
        format!("{whole:.0}")
    } else {
        format!("{:.1}", grid.bpm)
    }
}

/// The energy level as text, such as `Energy 4`, so it reads plainly in a comment.
pub fn energy_tag_value(energy: f32) -> String {
    format!("Energy {}", energy_level(energy))
}

fn confidence_of(provenance: AnalysisProvenance) -> f64 {
    match provenance {
        AnalysisProvenance::Estimated { confidence } => f64::from(confidence.clamp(0.0, 1.0)),
        AnalysisProvenance::ConfirmedByUser => 1.0,
    }
}

/// The analysis proposals for one track. `file` and `user` are the track's tag layers. A field
/// the user holds is left alone, and so is one whose shown value already says the same: the
/// same key in another notation, or the same tempo to one decimal.
pub fn analysis_proposals(
    values: &AnalysedValues,
    file: &[(TagField, String)],
    user: &[(TagField, String)],
    settings: AnalysisTagSettings,
) -> Vec<Proposal> {
    let settings = settings.checked();
    let user_holds = |field: TagField| user.iter().any(|(held, _)| *held == field);
    // Only fields the user does not hold are proposed, so what they show is the file's.
    let shown = |field: TagField| -> Option<&str> {
        file.iter()
            .find(|(held, _)| *held == field)
            .map(|(_, value)| value.trim())
            .filter(|value| !value.is_empty())
    };
    let proposal = |field, value: String, confidence: f64| Proposal {
        field,
        value,
        provider: ANALYSIS_PROVIDER.to_owned(),
        confidence,
        audio_matched: false,
    };

    let mut proposals = Vec::new();
    if let Some((grid, provenance)) = &values.grid
        && grid.bpm.is_finite()
        && grid.bpm > 0.0
        && !user_holds(TagField::Bpm)
    {
        let value = bpm_tag_value(grid);
        let same = shown(TagField::Bpm)
            .and_then(|text| text.replace(',', ".").parse::<f64>().ok())
            .is_some_and(|tagged| (tagged - grid.bpm).abs() < SAME_BPM);
        if !same {
            proposals.push(proposal(TagField::Bpm, value, confidence_of(*provenance)));
        }
    }
    if let Some(reading) = values.key
        && !user_holds(TagField::Key)
    {
        let same = shown(TagField::Key)
            .and_then(|text| text.parse::<Key>().ok())
            .is_some_and(|tagged| tagged == reading.key);
        if !same {
            proposals.push(proposal(
                TagField::Key,
                settings.key_notation.write(reading.key),
                f64::from(reading.confidence.clamp(0.0, 1.0)),
            ));
        }
    }
    if let (Some(field), Some((energy, confidence))) = (settings.energy_field, values.energy)
        && !user_holds(field)
    {
        let value = energy_tag_value(energy);
        if shown(field) != Some(value.as_str()) {
            proposals.push(proposal(
                field,
                value,
                f64::from(confidence.clamp(0.0, 1.0)),
            ));
        }
    }
    proposals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady_grid(bpm: f64) -> BeatGrid {
        BeatGrid {
            bpm,
            beats_s: (0..256)
                .map(|beat| 0.1 + f64::from(beat) * 60.0 / bpm)
                .collect(),
            first_downbeat: 0,
        }
    }

    fn drifting_grid() -> BeatGrid {
        let mut at = 0.0;
        let beats_s = (0..256)
            .map(|beat| {
                let here = at;
                at += 60.0 / (120.0 + f64::from(beat) * 0.02);
                here
            })
            .collect();
        BeatGrid {
            bpm: 122.0,
            beats_s,
            first_downbeat: 0,
        }
    }

    fn estimated(confidence: f32) -> AnalysisProvenance {
        AnalysisProvenance::Estimated { confidence }
    }

    fn reading(code: &str, confidence: f32) -> KeyReading {
        KeyReading {
            key: code.parse().unwrap(),
            tuning_cents: 0.0,
            confidence,
        }
    }

    fn tags(pairs: &[(TagField, &str)]) -> Vec<(TagField, String)> {
        pairs
            .iter()
            .map(|(field, value)| (*field, (*value).to_owned()))
            .collect()
    }

    fn proposed(proposals: &[Proposal]) -> Vec<(TagField, &str)> {
        proposals
            .iter()
            .map(|proposal| (proposal.field, proposal.value.as_str()))
            .collect()
    }

    #[test]
    fn a_constant_whole_tempo_is_written_whole_and_any_other_to_one_decimal() {
        assert_eq!(bpm_tag_value(&steady_grid(124.0)), "124");
        assert_eq!(bpm_tag_value(&steady_grid(124.004)), "124");
        assert_eq!(bpm_tag_value(&steady_grid(127.5)), "127.5");
        assert_eq!(bpm_tag_value(&steady_grid(123.98)), "124.0");
        assert_eq!(bpm_tag_value(&drifting_grid()), "122.0");
    }

    #[test]
    fn keys_are_written_in_the_chosen_notation() {
        let key: Key = "8A".parse().unwrap();
        assert_eq!(KeyNotation::Camelot.write(key), "8A");
        assert_eq!(KeyNotation::OpenKey.write(key), "1m");
        assert_eq!(KeyNotation::Musical.write(key), "Am");
        assert_eq!(KeyNotation::default(), KeyNotation::Camelot);
        for notation in KeyNotation::ALL {
            assert_eq!(KeyNotation::from_name(notation.name()), Some(notation));
        }
    }

    #[test]
    fn an_analysed_track_proposes_bpm_and_key_and_energy_only_once_a_field_is_chosen() {
        let values = AnalysedValues {
            grid: Some((steady_grid(124.0), estimated(0.9))),
            key: Some(reading("8A", 0.7)),
            energy: Some((0.5, 0.8)),
        };
        let off = analysis_proposals(&values, &[], &[], AnalysisTagSettings::default());
        assert_eq!(
            proposed(&off),
            [(TagField::Bpm, "124"), (TagField::Key, "8A")]
        );
        assert!(
            off.iter().all(|proposal| {
                proposal.provider == ANALYSIS_PROVIDER && !proposal.audio_matched
            })
        );
        assert_eq!(off[0].confidence, f64::from(0.9_f32));
        assert_eq!(off[1].confidence, f64::from(0.7_f32));

        let settings = AnalysisTagSettings {
            key_notation: KeyNotation::Musical,
            energy_field: Some(TagField::Comment),
        };
        let on = analysis_proposals(&values, &[], &[], settings);
        assert_eq!(
            proposed(&on),
            [
                (TagField::Bpm, "124"),
                (TagField::Key, "Am"),
                (TagField::Comment, "Energy 3"),
            ]
        );
    }

    #[test]
    fn a_corrected_grid_proposes_its_tempo_with_full_confidence() {
        let values = AnalysedValues {
            grid: Some((steady_grid(126.0), AnalysisProvenance::ConfirmedByUser)),
            ..AnalysedValues::default()
        };
        let proposals = analysis_proposals(&values, &[], &[], AnalysisTagSettings::default());
        assert_eq!(proposed(&proposals), [(TagField::Bpm, "126")]);
        assert_eq!(proposals[0].confidence, 1.0);
    }

    #[test]
    fn a_field_the_user_holds_is_never_proposed_over() {
        let values = AnalysedValues {
            grid: Some((steady_grid(124.0), estimated(0.9))),
            key: Some(reading("8A", 0.7)),
            energy: Some((0.9, 0.8)),
        };
        let user = tags(&[
            (TagField::Bpm, "125"),
            (TagField::Key, "3B"),
            (TagField::Comment, ""),
        ]);
        let settings = AnalysisTagSettings {
            energy_field: Some(TagField::Comment),
            ..AnalysisTagSettings::default()
        };
        assert!(analysis_proposals(&values, &[], &user, settings).is_empty());
    }

    #[test]
    fn a_file_that_already_says_the_same_gets_no_proposal_and_one_that_differs_does() {
        let values = AnalysedValues {
            grid: Some((steady_grid(124.0), estimated(0.9))),
            key: Some(reading("8A", 0.7)),
            energy: None,
        };
        let same = tags(&[(TagField::Bpm, "124.00"), (TagField::Key, "Am")]);
        assert!(analysis_proposals(&values, &same, &[], AnalysisTagSettings::default()).is_empty());

        let differs = tags(&[(TagField::Bpm, "62"), (TagField::Key, "Dm")]);
        assert_eq!(
            proposed(&analysis_proposals(
                &values,
                &differs,
                &[],
                AnalysisTagSettings::default()
            )),
            [(TagField::Bpm, "124"), (TagField::Key, "8A")]
        );
    }

    #[test]
    fn energy_only_goes_in_a_field_on_the_list() {
        let values = AnalysedValues {
            energy: Some((0.95, 0.8)),
            ..AnalysedValues::default()
        };
        let settings = AnalysisTagSettings {
            energy_field: Some(TagField::Title),
            ..AnalysisTagSettings::default()
        };
        assert!(analysis_proposals(&values, &[], &[], settings).is_empty());
        let composer = AnalysisTagSettings {
            energy_field: Some(TagField::Composer),
            ..AnalysisTagSettings::default()
        };
        assert_eq!(
            proposed(&analysis_proposals(&values, &[], &[], composer)),
            [(TagField::Composer, "Energy 5")]
        );
    }
}

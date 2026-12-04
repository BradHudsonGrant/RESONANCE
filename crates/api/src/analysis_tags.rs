//! Analysed BPM, key and energy offered as proposals for the file's tags.

use resonance_core::analysis_tags::{
    AnalysisTagSettings as CoreSettings, ENERGY_FIELDS, KeyNotation, analysis_proposals,
};
use resonance_db::{Database, DbError};

use crate::Api;
use crate::command::{AnalysisTagSettings, KeyNotationName};
use crate::error::ApiError;
use crate::staging::{tag_field, tag_name};

/// Proposes the analysed values of each track again, replacing its pending analysis proposals.
pub(crate) fn propose_analysed_tags(db: &mut Database, track_ids: &[i64]) -> Result<(), DbError> {
    if track_ids.is_empty() {
        return Ok(());
    }
    let settings = db.analysis_tag_settings()?;
    db.store_analysis_proposals(track_ids, |values, layers| {
        analysis_proposals(values, &layers.file, &layers.user, settings)
    })
}

fn described(settings: CoreSettings) -> AnalysisTagSettings {
    AnalysisTagSettings {
        key_notation: match settings.key_notation {
            KeyNotation::Camelot => KeyNotationName::Camelot,
            KeyNotation::OpenKey => KeyNotationName::OpenKey,
            KeyNotation::Musical => KeyNotationName::Musical,
        },
        energy_field: settings.energy_field.map(tag_name),
        energy_fields: ENERGY_FIELDS.into_iter().map(tag_name).collect(),
    }
}

impl Api {
    pub(crate) fn analysis_tag_settings(&self) -> Result<AnalysisTagSettings, ApiError> {
        self.locked_library()
            .analysis_tag_settings()
            .map(described)
            .map_err(ApiError::library_unreadable)
    }

    pub(crate) fn set_analysis_tag_settings(
        &self,
        settings: &AnalysisTagSettings,
    ) -> Result<AnalysisTagSettings, ApiError> {
        let energy_field = settings.energy_field.map(tag_field);
        if let Some(field) = energy_field
            && !ENERGY_FIELDS.contains(&field)
        {
            return Err(ApiError::invalid_input(format!(
                "Energy cannot go in the {} field.",
                field.name()
            )));
        }
        let settings = CoreSettings {
            key_notation: match settings.key_notation {
                KeyNotationName::Camelot => KeyNotation::Camelot,
                KeyNotationName::OpenKey => KeyNotation::OpenKey,
                KeyNotationName::Musical => KeyNotation::Musical,
            },
            energy_field,
        };
        let mut library = self.locked_library();
        let before = library
            .analysis_tag_settings()
            .map_err(ApiError::library_unreadable)?;
        library
            .save_analysis_tag_settings(settings)
            .map_err(ApiError::library_unreadable)?;
        if before != settings {
            let tracks = library
                .analysed_tracks()
                .map_err(ApiError::library_unreadable)?;
            propose_analysed_tags(&mut library, &tracks).map_err(ApiError::library_unreadable)?;
            drop(library);
            self.library_edited();
        }
        Ok(described(settings))
    }
}

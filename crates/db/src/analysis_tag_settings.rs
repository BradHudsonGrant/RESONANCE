use resonance_core::analysis_tags::{AnalysisTagSettings, ENERGY_FIELDS, KeyNotation};
use rusqlite::params;

use crate::{Database, DbError};

const KEY_NOTATION: &str = "analysis_key_notation";
const ENERGY_FIELD: &str = "analysis_energy_field";

/// Stored as its place in `KeyNotation::ALL`.
fn notation_code(notation: KeyNotation) -> i64 {
    KeyNotation::ALL
        .iter()
        .position(|known| *known == notation)
        .map_or(0, |index| index as i64)
}

impl Database {
    /// How analysed values are written to files, as the user last left it, or the defaults.
    pub fn analysis_tag_settings(&self) -> Result<AnalysisTagSettings, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT name, value FROM table_setting WHERE name IN (?1, ?2)")?;
        let mut settings = AnalysisTagSettings::default();
        let stored = statement.query_map(params![KEY_NOTATION, ENERGY_FIELD], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in stored {
            let (name, value) = row?;
            let index = usize::try_from(value).ok();
            match name.as_str() {
                KEY_NOTATION => {
                    settings.key_notation = index
                        .and_then(|index| KeyNotation::ALL.get(index).copied())
                        .unwrap_or_default();
                }
                // 0 is off, and n is the nth energy field.
                _ => {
                    settings.energy_field = index
                        .and_then(|index| index.checked_sub(1))
                        .and_then(|index| ENERGY_FIELDS.get(index).copied());
                }
            }
        }
        Ok(settings)
    }

    pub fn save_analysis_tag_settings(
        &mut self,
        settings: AnalysisTagSettings,
    ) -> Result<(), DbError> {
        let settings = settings.checked();
        let energy = settings
            .energy_field
            .and_then(|field| ENERGY_FIELDS.iter().position(|known| *known == field))
            .map_or(0, |index| index as i64 + 1);
        let transaction = self.connection.transaction()?;
        {
            let mut set = transaction.prepare(
                "INSERT INTO table_setting (name, value) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            )?;
            set.execute(params![KEY_NOTATION, notation_code(settings.key_notation)])?;
            set.execute(params![ENERGY_FIELD, energy])?;
        }
        transaction.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use resonance_core::library::TagField;

    use super::*;

    #[test]
    fn a_new_library_writes_camelot_keys_and_no_energy() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(
            db.analysis_tag_settings().unwrap(),
            AnalysisTagSettings::default()
        );
    }

    #[test]
    fn analysis_tag_settings_read_back_as_saved() {
        let mut db = Database::open_in_memory().unwrap();
        for notation in KeyNotation::ALL {
            for energy_field in [None, Some(TagField::Comment), Some(TagField::Composer)] {
                let settings = AnalysisTagSettings {
                    key_notation: notation,
                    energy_field,
                };
                db.save_analysis_tag_settings(settings).unwrap();
                assert_eq!(db.analysis_tag_settings().unwrap(), settings);
            }
        }
        db.save_analysis_tag_settings(AnalysisTagSettings {
            key_notation: KeyNotation::OpenKey,
            energy_field: Some(TagField::Title),
        })
        .unwrap();
        assert_eq!(db.analysis_tag_settings().unwrap().energy_field, None);
    }
}

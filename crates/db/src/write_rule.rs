use resonance_core::write_rule::WriteRule;
use rusqlite::{OptionalExtension, params};

use crate::{Database, DbError};

/// Stored as its place in `WriteRule::ALL`.
const WRITE_RULE: &str = "tag_write_rule";
/// Set by the migration that brought the rule in, when edits were waiting from before.
const LIST_WAITING: &str = "list_waiting_edits";

impl Database {
    fn stored_setting(&self, name: &str) -> Result<Option<i64>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM table_setting WHERE name = ?1",
                [name],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn write_rule(&self) -> Result<WriteRule, DbError> {
        Ok(self
            .stored_setting(WRITE_RULE)?
            .and_then(|value| usize::try_from(value).ok())
            .and_then(|index| WriteRule::ALL.get(index).copied())
            .unwrap_or_default())
    }

    pub fn save_write_rule(&mut self, rule: WriteRule) -> Result<(), DbError> {
        let index = WriteRule::ALL
            .iter()
            .position(|known| *known == rule)
            .map_or(0, |index| index as i64);
        self.connection.execute(
            "INSERT INTO table_setting (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            params![WRITE_RULE, index],
        )?;
        Ok(())
    }

    /// Whether edits from before Save wrote files still have to be listed for the user.
    pub fn should_list_waiting_edits(&self) -> Result<bool, DbError> {
        Ok(self.stored_setting(LIST_WAITING)?.is_some() && self.count_unwritten_tracks()? > 0)
    }

    pub fn waiting_edits_listed(&mut self) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM table_setting WHERE name = ?1", [LIST_WAITING])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_write_rule_reads_back_as_saved() {
        let mut db = Database::open_in_memory().unwrap();
        assert_eq!(db.write_rule().unwrap(), WriteRule::Always);
        for rule in [WriteRule::Ask, WriteRule::Always] {
            db.save_write_rule(rule).unwrap();
            assert_eq!(db.write_rule().unwrap(), rule);
        }
    }

    #[test]
    fn a_new_library_has_no_waiting_edits_to_list() {
        let db = Database::open_in_memory().unwrap();
        assert!(!db.should_list_waiting_edits().unwrap());
    }
}

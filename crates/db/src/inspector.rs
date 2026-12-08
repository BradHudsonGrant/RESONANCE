use resonance_core::inspector::clamp_width;
use rusqlite::{OptionalExtension, params};

use crate::{Database, DbError};

const WIDTH: &str = "inspector_width";

impl Database {
    /// The inspector width the user dragged, or none while the window decides it.
    pub fn inspector_width(&self) -> Result<Option<u16>, DbError> {
        let stored = self
            .connection
            .query_row(
                "SELECT value FROM table_setting WHERE name = ?1",
                params![WIDTH],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        Ok(stored
            .and_then(|width| u16::try_from(width).ok())
            .map(clamp_width))
    }

    pub fn save_inspector_width(&mut self, width_px: Option<u16>) -> Result<(), DbError> {
        match width_px {
            Some(width) => self.connection.execute(
                "INSERT INTO table_setting (name, value) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                params![WIDTH, clamp_width(width)],
            )?,
            None => self
                .connection
                .execute("DELETE FROM table_setting WHERE name = ?1", params![WIDTH])?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_width_is_kept_until_it_is_reset() {
        let mut db = Database::open_in_memory().unwrap();
        assert_eq!(db.inspector_width().unwrap(), None);
        db.save_inspector_width(Some(512)).unwrap();
        assert_eq!(db.inspector_width().unwrap(), Some(512));
        db.save_inspector_width(Some(9000)).unwrap();
        assert_eq!(db.inspector_width().unwrap(), Some(720));
        db.save_inspector_width(None).unwrap();
        assert_eq!(db.inspector_width().unwrap(), None);
    }
}

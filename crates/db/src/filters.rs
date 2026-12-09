use resonance_core::filter::FilterTerm;
use resonance_core::quick_filters::{FilterUse, QuickFilterBar};
use rusqlite::{OptionalExtension, params};

use crate::{Database, DbError};

const RECOMMEND: &str = "recommend_quick_filters";

impl Database {
    /// Counts one use of a filter, for recommending quick filters.
    pub fn record_filter_use(&mut self, term: &FilterTerm, now_ms: i64) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO filter_use (term, uses, last_used_ms) VALUES (?1, 1, ?2)
             ON CONFLICT (term) DO UPDATE SET uses = uses + 1, last_used_ms = excluded.last_used_ms",
            params![term.key(), now_ms],
        )?;
        Ok(())
    }

    /// Every counted filter this build can read.
    pub fn filter_uses(&self) -> Result<Vec<FilterUse>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT term, uses, last_used_ms FROM filter_use")?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u32>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(key, uses, last_used_ms)| {
                FilterTerm::from_key(&key).ok().map(|term| FilterUse {
                    term,
                    uses,
                    last_used_ms,
                })
            })
            .collect())
    }

    pub fn quick_filter_bar(&self) -> Result<QuickFilterBar, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT term FROM quick_filter ORDER BY position")?;
        let pinned = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|key| FilterTerm::from_key(&key).ok())
            .collect();
        let mut statement = self
            .connection
            .prepare("SELECT term FROM quick_filter_dismissed ORDER BY term")?;
        let dismissed = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let recommend: Option<i64> = self
            .connection
            .query_row(
                "SELECT value FROM table_setting WHERE name = ?1",
                [RECOMMEND],
                |row| row.get(0),
            )
            .optional()?;
        Ok(QuickFilterBar {
            pinned,
            dismissed,
            recommend: recommend.is_none_or(|value| value != 0),
        })
    }

    pub fn save_quick_filter_bar(&mut self, bar: &QuickFilterBar) -> Result<(), DbError> {
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM quick_filter", [])?;
        transaction.execute("DELETE FROM quick_filter_dismissed", [])?;
        {
            let mut pin =
                transaction.prepare("INSERT INTO quick_filter (position, term) VALUES (?1, ?2)")?;
            for (position, term) in bar.pinned.iter().enumerate() {
                pin.execute(params![position as i64, term.key()])?;
            }
            let mut dismiss = transaction
                .prepare("INSERT OR IGNORE INTO quick_filter_dismissed (term) VALUES (?1)")?;
            for key in &bar.dismissed {
                dismiss.execute([key])?;
            }
        }
        transaction.execute(
            "INSERT INTO table_setting (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            params![RECOMMEND, i64::from(bar.recommend)],
        )?;
        transaction.commit()?;
        Ok(())
    }
}

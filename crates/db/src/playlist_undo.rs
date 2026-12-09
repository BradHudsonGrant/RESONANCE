//! Playlist edits in the operation journal. An edit and its record are written in one
//! transaction, so there is never a pending playlist operation to recover.

use std::collections::{BTreeMap, BTreeSet};

use resonance_core::journal::{OperationKind, OperationState};
use resonance_core::playlist_undo::{
    PlaylistChange, PlaylistEdit, PlaylistEntry, PlaylistSide, PlaylistSnapshot, PlaylistTrack,
    PlaylistUndoRefusal, check_undo, edit_summary, playlist_changes, touched_tracks,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::operations::set_operation_state;
use crate::playlists::name_taken;
use crate::search::now_unix_ns;
use crate::{Database, DbError, StoredOperation};

const ENTRY_COLUMNS: &str = "name, parent_id, position, folder, created_ns, search, pill, terms";

fn entry_from(row: &Row<'_>, at: usize) -> rusqlite::Result<PlaylistEntry> {
    Ok(PlaylistEntry {
        name: row.get(at)?,
        parent: row.get(at + 1)?,
        position: row.get(at + 2)?,
        folder: row.get(at + 3)?,
        created_ns: row.get(at + 4)?,
        search: row.get(at + 5)?,
        pill: row.get(at + 6)?,
        terms: row.get(at + 7)?,
    })
}

fn current_tracks(
    connection: &Connection,
    playlist_id: i64,
) -> Result<Vec<PlaylistTrack>, DbError> {
    Ok(connection
        .prepare_cached(
            "SELECT track_id, position, added_ns FROM playlist_item WHERE playlist_id = ?1
             ORDER BY position, track_id",
        )?
        .query_map([playlist_id], |row| {
            Ok(PlaylistTrack {
                track_id: row.get(0)?,
                position: row.get(1)?,
                added_ns: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

fn current_entry(
    connection: &Connection,
    playlist_id: i64,
) -> Result<Option<PlaylistEntry>, DbError> {
    Ok(connection
        .prepare_cached(&format!(
            "SELECT {ENTRY_COLUMNS} FROM playlist WHERE id = ?1"
        ))?
        .query_row([playlist_id], |row| entry_from(row, 0))
        .optional()?)
}

/// Every playlist's entry, with the tracks of `tracks_of`.
fn snapshot(
    connection: &Connection,
    tracks_of: impl IntoIterator<Item = i64>,
) -> Result<PlaylistSnapshot, DbError> {
    let entries = connection
        .prepare_cached(&format!("SELECT id, {ENTRY_COLUMNS} FROM playlist"))?
        .query_map([], |row| Ok((row.get(0)?, entry_from(row, 1)?)))?
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let mut tracks = BTreeMap::new();
    for playlist_id in tracks_of {
        tracks.insert(playlist_id, current_tracks(connection, playlist_id)?);
    }
    Ok(PlaylistSnapshot { entries, tracks })
}

/// What an edit returns, with the playlist its words are about.
pub(crate) struct Edited<T> {
    pub value: T,
    pub playlist_id: i64,
    pub edit: PlaylistEdit,
}

fn record_side(
    tx: &Transaction<'_>,
    operation_id: i64,
    playlist_id: i64,
    after: bool,
    side: &PlaylistSide,
) -> Result<(), DbError> {
    let entry = side.entry.as_ref();
    tx.prepare_cached(
        "INSERT INTO operation_playlist (operation_id, playlist_id, after, name, parent_id,
             position, folder, created_ns, search, pill, terms, tracks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?
    .execute(params![
        operation_id,
        playlist_id,
        after,
        entry.map(|entry| &entry.name),
        entry.and_then(|entry| entry.parent),
        entry.map(|entry| entry.position),
        entry.map(|entry| entry.folder),
        entry.map(|entry| entry.created_ns),
        entry.and_then(|entry| entry.search.as_ref()),
        entry.and_then(|entry| entry.pill.as_ref()),
        entry.and_then(|entry| entry.terms.as_ref()),
        side.tracks.is_some(),
    ])?;
    let mut item = tx.prepare_cached(
        "INSERT INTO operation_playlist_item (operation_id, playlist_id, after, track_id,
             position, added_ns)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for track in side.tracks.iter().flatten() {
        item.execute(params![
            operation_id,
            playlist_id,
            after,
            track.track_id,
            track.position,
            track.added_ns
        ])?;
    }
    Ok(())
}

/// Journals the playlists that differ between the snapshots as one applied operation.
fn record(
    tx: &Transaction<'_>,
    edit: &PlaylistEdit,
    playlist_id: i64,
    before: &PlaylistSnapshot,
    after: &PlaylistSnapshot,
) -> Result<bool, DbError> {
    let changes = playlist_changes(before, after);
    if changes.is_empty() {
        return Ok(false);
    }
    let now = now_unix_ns();
    tx.execute(
        "INSERT INTO operation (kind, state, summary, forward_json, inverse_json, created_ns,
             applied_ns)
         VALUES (?1, ?2, ?3, '{}', '{}', ?4, ?4)",
        params![
            OperationKind::EditPlaylists.name(),
            OperationState::Applied.name(),
            edit_summary(edit, playlist_id, &changes),
            now
        ],
    )?;
    let operation_id = tx.last_insert_rowid();
    for change in &changes {
        record_side(tx, operation_id, change.playlist_id, false, &change.before)?;
        record_side(tx, operation_id, change.playlist_id, true, &change.after)?;
    }
    Ok(true)
}

fn stored_changes(
    connection: &Connection,
    operation_id: i64,
) -> Result<Vec<PlaylistChange>, DbError> {
    let mut sides: BTreeMap<i64, (PlaylistSide, PlaylistSide)> = BTreeMap::new();
    let rows: Vec<(i64, bool, Option<PlaylistEntry>, bool)> = connection
        .prepare_cached(&format!(
            "SELECT playlist_id, after, name IS NOT NULL, tracks, {ENTRY_COLUMNS}
             FROM operation_playlist WHERE operation_id = ?1"
        ))?
        .query_map([operation_id], |row| {
            let present: bool = row.get(2)?;
            Ok((
                row.get(0)?,
                row.get(1)?,
                present.then(|| entry_from(row, 4)).transpose()?,
                row.get(3)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut items = connection.prepare_cached(
        "SELECT track_id, position, added_ns FROM operation_playlist_item
         WHERE operation_id = ?1 AND playlist_id = ?2 AND after = ?3
         ORDER BY position, track_id",
    )?;
    for (playlist_id, after, entry, has_tracks) in rows {
        let tracks = if has_tracks {
            Some(
                items
                    .query_map(params![operation_id, playlist_id, after], |row| {
                        Ok(PlaylistTrack {
                            track_id: row.get(0)?,
                            position: row.get(1)?,
                            added_ns: row.get(2)?,
                        })
                    })?
                    .collect::<Result<_, _>>()?,
            )
        } else {
            None
        };
        let pair = sides.entry(playlist_id).or_default();
        let side = if after { &mut pair.1 } else { &mut pair.0 };
        *side = PlaylistSide { entry, tracks };
    }
    Ok(sides
        .into_iter()
        .map(|(playlist_id, (before, after))| PlaylistChange {
            playlist_id,
            before,
            after,
        })
        .collect())
}

/// Whether a folder the undo removes holds an item the undo leaves.
fn holds_others(
    connection: &Connection,
    folder_id: i64,
    removed: &BTreeSet<i64>,
) -> Result<bool, DbError> {
    let children: Vec<i64> = connection
        .prepare_cached("SELECT id FROM playlist WHERE parent_id = ?1")?
        .query_map([folder_id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(children.iter().any(|child| !removed.contains(child)))
}

fn put_back(
    tx: &Transaction<'_>,
    changes: &[PlaylistChange],
    operation_id: i64,
) -> Result<(), DbError> {
    // Folders come back before what they held, and names swap among the items put back.
    tx.pragma_update(None, "defer_foreign_keys", true)?;
    for change in changes {
        if change.before.entry.is_none() {
            tx.execute("DELETE FROM playlist WHERE id = ?1", [change.playlist_id])?;
        } else if change.after.entry.is_some() {
            tx.execute(
                "UPDATE playlist SET name = char(1) || id WHERE id = ?1",
                [change.playlist_id],
            )?;
        }
    }
    for change in changes {
        let Some(entry) = &change.before.entry else {
            continue;
        };
        if name_taken(tx, &entry.name, entry.parent, Some(change.playlist_id))? {
            return Err(PlaylistUndoRefusal::NameTaken {
                name: entry.name.clone(),
            }
            .into());
        }
        tx.prepare_cached(
            "INSERT INTO playlist (id, name, parent_id, position, folder, created_ns, search,
                 pill, terms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, parent_id = excluded.parent_id,
                 position = excluded.position",
        )?
        .execute(params![
            change.playlist_id,
            entry.name,
            entry.parent,
            entry.position,
            entry.folder,
            entry.created_ns,
            entry.search,
            entry.pill,
            entry.terms,
        ])?;
        let Some(tracks) = &change.before.tracks else {
            continue;
        };
        let mut take = tx
            .prepare_cached("DELETE FROM playlist_item WHERE playlist_id = ?1 AND track_id = ?2")?;
        for track_id in touched_tracks(change) {
            take.execute(params![change.playlist_id, track_id])?;
        }
        // A track folded into another since the edit is gone, and stays gone.
        let mut item = tx.prepare_cached(
            "INSERT INTO playlist_item (playlist_id, track_id, position, added_ns)
             SELECT ?1, id, ?3, ?4 FROM track WHERE id = ?2",
        )?;
        for track in tracks {
            item.execute(params![
                change.playlist_id,
                track.track_id,
                track.position,
                track.added_ns
            ])?;
        }
    }
    set_operation_state(
        tx,
        operation_id,
        OperationState::Undone,
        &summary(tx, operation_id)?,
    )
}

fn summary(connection: &Connection, operation_id: i64) -> Result<String, DbError> {
    Ok(connection.query_row(
        "SELECT summary FROM operation WHERE id = ?1",
        [operation_id],
        |row| row.get(0),
    )?)
}

impl Database {
    /// Runs a playlist edit and journals what it changed in the same transaction. `tracks_of`
    /// names the playlists whose tracks it can change; a playlist it makes is added.
    pub(crate) fn edit_playlists<T>(
        &mut self,
        tracks_of: &[i64],
        run: impl FnOnce(&Transaction<'_>) -> Result<Edited<T>, DbError>,
    ) -> Result<T, DbError> {
        let tx = self.connection.transaction()?;
        let before = snapshot(&tx, tracks_of.iter().copied())?;
        let edited = run(&tx)?;
        let made: Vec<i64> = tx
            .prepare_cached("SELECT id FROM playlist")?
            .query_map([], |row| row.get(0))?
            .filter(|id| {
                id.as_ref()
                    .map_or(true, |id| !before.entries.contains_key(id))
            })
            .collect::<Result<_, _>>()?;
        let after = snapshot(&tx, tracks_of.iter().copied().chain(made))?;
        let journaled = record(&tx, &edited.edit, edited.playlist_id, &before, &after)?;
        tx.commit()?;
        if journaled {
            self.operation_settled();
        }
        Ok(edited.value)
    }

    /// Puts back what a playlist edit changed, when every playlist it changed is still as the
    /// edit left it. Nothing changes otherwise.
    pub fn undo_playlist_edit(&mut self, operation_id: i64) -> Result<StoredOperation, DbError> {
        let tx = self.connection.transaction()?;
        let state: Option<String> = tx
            .query_row(
                "SELECT state FROM operation WHERE id = ?1 AND kind = ?2",
                params![operation_id, OperationKind::EditPlaylists.name()],
                |row| row.get(0),
            )
            .optional()?;
        if state.as_deref() != Some(OperationState::Applied.name()) {
            return Err(PlaylistUndoRefusal::NotApplied.into());
        }
        let changes = stored_changes(&tx, operation_id)?;
        let removed: BTreeSet<i64> = changes
            .iter()
            .filter(|change| change.before.entry.is_none())
            .map(|change| change.playlist_id)
            .collect();
        for change in &changes {
            let now = PlaylistSide {
                entry: current_entry(&tx, change.playlist_id)?,
                tracks: change
                    .after
                    .tracks
                    .as_ref()
                    .map(|_| current_tracks(&tx, change.playlist_id))
                    .transpose()?,
            };
            let others = removed.contains(&change.playlist_id)
                && holds_others(&tx, change.playlist_id, &removed)?;
            check_undo(change, &now, others)?;
        }
        put_back(&tx, &changes, operation_id)?;
        tx.commit()?;
        self.operation_settled();
        self.operation(operation_id)?
            .ok_or(DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
    }
}

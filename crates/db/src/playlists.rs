use std::collections::{HashMap, HashSet};

use resonance_core::filter::{FilterTerm, terms_from_key, terms_key};
use resonance_core::playlists::{
    PlaylistMove, free_playlist_name, move_tracks, normalise_playlist_name,
};
use resonance_core::search::FilterPill;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params, params_from_iter};

use crate::{Database, DbError, TrackRow, search};

/// A playlist as the sidebar lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    pub position: i64,
    pub contents: PlaylistContents,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistContents {
    /// Tracks in the user's order.
    Tracks { track_count: u32 },
    /// The tracks of another app's playlist, which only that playlist changes.
    Mirror {
        track_count: u32,
        external_library_id: i64,
    },
    /// Filters, never tracks, so new tracks that match show in it.
    Smart(SmartFilters),
}

impl PlaylistSummary {
    /// Missing for a smart playlist, whose matches change with the library.
    pub fn track_count(&self) -> Option<u32> {
        match self.contents {
            PlaylistContents::Tracks { track_count }
            | PlaylistContents::Mirror { track_count, .. } => Some(track_count),
            PlaylistContents::Smart(_) => None,
        }
    }

    pub fn is_mirror(&self) -> bool {
        matches!(self.contents, PlaylistContents::Mirror { .. })
    }
}

/// What a smart playlist looks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SmartFilters {
    pub search: Option<String>,
    pub pill: FilterPill,
    pub terms: Vec<FilterTerm>,
}

/// A playlist a track belongs to, as shown on track rows and in the inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaylist {
    pub id: i64,
    pub name: String,
}

const SELECT_PLAYLIST: &str = "SELECT
        p.id,
        p.name,
        p.position,
        (
            SELECT count(*)
            FROM playlist_item item
            WHERE item.playlist_id = p.id
              AND EXISTS (
                  SELECT 1
                  FROM asset
                  WHERE asset.track_id = item.track_id
                    AND asset.included = 1
              )
        ) AS track_count,
        p.external_library_id,
        p.search,
        p.pill,
        p.terms
    FROM playlist p";

fn pill_name(pill: FilterPill) -> Option<&'static str> {
    match pill {
        FilterPill::All => None,
        FilterPill::Favourites => Some("favourites"),
        FilterPill::Recent => Some("recent"),
        FilterPill::Analysed => Some("analysed"),
        FilterPill::Unanalysed => Some("unanalysed"),
    }
}

fn pill_from_name(name: Option<&str>) -> FilterPill {
    match name {
        Some("favourites") => FilterPill::Favourites,
        Some("recent") => FilterPill::Recent,
        Some("analysed") => FilterPill::Analysed,
        Some("unanalysed") => FilterPill::Unanalysed,
        _ => FilterPill::All,
    }
}

fn playlist_summary(row: &Row<'_>) -> rusqlite::Result<PlaylistSummary> {
    let track_count = row.get(3)?;
    let external_library_id: Option<i64> = row.get(4)?;
    let terms: Option<String> = row.get(7)?;
    let contents = match (terms, external_library_id) {
        (Some(terms), _) => PlaylistContents::Smart(SmartFilters {
            search: row.get(5)?,
            pill: pill_from_name(row.get::<_, Option<String>>(6)?.as_deref()),
            terms: terms_from_key(&terms),
        }),
        (None, Some(external_library_id)) => PlaylistContents::Mirror {
            track_count,
            external_library_id,
        },
        (None, None) => PlaylistContents::Tracks { track_count },
    };
    Ok(PlaylistSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        position: row.get(2)?,
        contents,
    })
}

/// Whether another playlist than `except` has the name.
fn name_taken(
    connection: &Connection,
    name: &str,
    except: Option<i64>,
) -> Result<bool, rusqlite::Error> {
    connection
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM playlist WHERE name = ?1 AND id IS NOT ?2)")?
        .query_row(params![name, except], |row| row.get(0))
}

pub(crate) fn free_name(connection: &Connection, base: &str) -> Result<String, DbError> {
    Ok(free_playlist_name(base, |name| {
        name_taken(connection, name, None)
    })?)
}

pub(crate) fn next_position(connection: &Connection) -> Result<i64, DbError> {
    Ok(connection.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist",
        [],
        |row| row.get(0),
    )?)
}

/// Whether the playlist is there, and an error when the user can't change its tracks.
fn holds_own_tracks(connection: &Connection, playlist_id: i64) -> Result<bool, DbError> {
    let kind: Option<(bool, bool)> = connection
        .query_row(
            "SELECT external_library_id IS NOT NULL, terms IS NOT NULL FROM playlist WHERE id = ?1",
            [playlist_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match kind {
        None => Ok(false),
        Some((true, _)) => Err(DbError::MirrorPlaylist),
        Some((_, true)) => Err(DbError::SmartPlaylist),
        Some((false, false)) => Ok(true),
    }
}

/// Gives the playlist's tracks in order, each with whether the library shows it.
fn playlist_order(connection: &Connection, playlist_id: i64) -> Result<Vec<(i64, bool)>, DbError> {
    Ok(connection
        .prepare_cached(
            "SELECT item.track_id, EXISTS (
                 SELECT 1 FROM asset WHERE asset.track_id = item.track_id AND asset.included = 1
             )
             FROM playlist_item item
             WHERE item.playlist_id = ?1
             ORDER BY item.position, item.track_id",
        )?
        .query_map([playlist_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// Turns the smart views into smart playlists after the rest, and drops their table. One whose name
/// a collection has gets a number.
pub(crate) fn take_in_smart_views(tx: &Transaction<'_>) -> Result<(), DbError> {
    let views: Vec<(i64, String)> = tx
        .prepare("SELECT id, name FROM smart_view ORDER BY position, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, name) in views {
        tx.execute(
            "INSERT INTO playlist (name, position, created_ns, search, pill, terms)
             SELECT ?2, ?3, created_ns, search, pill, terms FROM smart_view WHERE id = ?1",
            params![id, free_name(tx, &name)?, next_position(tx)?],
        )?;
    }
    tx.execute("DROP TABLE smart_view", [])?;
    Ok(())
}

impl Database {
    /// Every playlist in sidebar order.
    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, DbError> {
        let mut stmt = self
            .connection
            .prepare(&format!("{SELECT_PLAYLIST} ORDER BY p.position, p.id"))?;
        let rows = stmt
            .query_map([], playlist_summary)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn playlist(&self, playlist_id: i64) -> Result<Option<PlaylistSummary>, DbError> {
        let mut stmt = self
            .connection
            .prepare(&format!("{SELECT_PLAYLIST} WHERE p.id = ?1"))?;
        stmt.query_row([playlist_id], playlist_summary)
            .optional()
            .map_err(DbError::from)
    }

    fn known_playlist(&self, playlist_id: i64) -> Result<PlaylistSummary, DbError> {
        self.playlist(playlist_id)?
            .ok_or(DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Creates an empty playlist at the end of the list.
    pub fn create_playlist(&mut self, name: &str) -> Result<PlaylistSummary, DbError> {
        self.add_playlist(name, None)
    }

    /// Saves filters as a smart playlist at the end of the list.
    pub fn create_smart_playlist(
        &mut self,
        name: &str,
        filters: &SmartFilters,
    ) -> Result<PlaylistSummary, DbError> {
        self.add_playlist(name, Some(filters))
    }

    fn add_playlist(
        &mut self,
        name: &str,
        filters: Option<&SmartFilters>,
    ) -> Result<PlaylistSummary, DbError> {
        let name = normalise_playlist_name(name)?;
        let tx = self.connection.transaction()?;
        if name_taken(&tx, &name, None)? {
            return Err(DbError::DuplicatePlaylistName { name });
        }
        let search = filters
            .and_then(|filters| filters.search.as_deref())
            .map(str::trim)
            .filter(|text| !text.is_empty());
        tx.execute(
            "INSERT INTO playlist (name, position, created_ns, search, pill, terms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &name,
                next_position(&tx)?,
                search::now_unix_ns(),
                search,
                filters.and_then(|filters| pill_name(filters.pill)),
                filters.map(|filters| terms_key(&filters.terms)),
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        self.known_playlist(id)
    }

    /// Copies a playlist to the place after it. The copy of a playlist that follows a file holds
    /// its tracks as the user's own. `None` when there is none with `playlist_id`.
    pub fn duplicate_playlist(
        &mut self,
        playlist_id: i64,
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let Some(original) = self.playlist(playlist_id)? else {
            return Ok(None);
        };
        let tx = self.connection.transaction()?;
        tx.execute(
            "UPDATE playlist SET position = position + 1 WHERE position > ?1",
            [original.position],
        )?;
        tx.execute(
            "INSERT INTO playlist (name, position, created_ns, search, pill, terms)
             SELECT ?2, position + 1, ?3, search, pill, terms FROM playlist WHERE id = ?1",
            params![
                playlist_id,
                free_name(&tx, &original.name)?,
                search::now_unix_ns()
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO playlist_item (playlist_id, track_id, position, added_ns)
             SELECT ?2, track_id, position, added_ns FROM playlist_item WHERE playlist_id = ?1",
            [playlist_id, id],
        )?;
        tx.commit()?;
        self.playlist(id)
    }

    /// Renames a playlist, returning `None` if none has `playlist_id`.
    pub fn rename_playlist(
        &mut self,
        playlist_id: i64,
        name: &str,
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let name = normalise_playlist_name(name)?;
        let Some(playlist) = self.playlist(playlist_id)? else {
            return Ok(None);
        };
        if playlist.is_mirror() {
            return Err(DbError::MirrorPlaylist);
        }
        if name_taken(&self.connection, &name, Some(playlist_id))? {
            return Err(DbError::DuplicatePlaylistName { name });
        }
        self.connection.execute(
            "UPDATE playlist SET name = ?2 WHERE id = ?1",
            params![playlist_id, &name],
        )?;
        self.playlist(playlist_id)
    }

    /// Deletes a playlist without modifying tracks or files on disk. Deleting a mirror stops
    /// following its playlist, and the playlist file stays as it is.
    pub fn delete_playlist(&mut self, playlist_id: i64) -> Result<bool, DbError> {
        let tx = self.connection.transaction()?;
        let library: Option<i64> = tx
            .query_row(
                "SELECT external_library_id FROM playlist WHERE id = ?1",
                [playlist_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let changed = tx.execute("DELETE FROM playlist WHERE id = ?1", [playlist_id])?;
        if let Some(library) = library {
            tx.execute("DELETE FROM external_library WHERE id = ?1", [library])?;
        }
        tx.commit()?;
        Ok(changed > 0)
    }

    /// Adds tracks to the end of a playlist in the order given. One it already holds stays where
    /// it is.
    pub fn add_tracks_to_playlist(
        &mut self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let tx = self.connection.transaction()?;
        if !holds_own_tracks(&tx, playlist_id)? {
            return Ok(None);
        }
        if !track_ids.is_empty() {
            let mut next_position: i64 = tx.query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_item WHERE playlist_id = ?1",
                [playlist_id],
                |row| row.get(0),
            )?;
            let added_ns = search::now_unix_ns();
            let mut insert = tx.prepare(
                "INSERT OR IGNORE INTO playlist_item (playlist_id, track_id, position, added_ns)
                 SELECT ?1, id, ?3, ?4
                 FROM track
                 WHERE id = ?2",
            )?;
            for &track_id in track_ids {
                let inserted =
                    insert.execute(params![playlist_id, track_id, next_position, added_ns])?;
                if inserted > 0 {
                    next_position += 1;
                }
            }
        }
        tx.commit()?;
        self.playlist(playlist_id)
    }

    /// Removes tracks from a playlist without deleting the tracks themselves.
    pub fn remove_tracks_from_playlist(
        &mut self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let tx = self.connection.transaction()?;
        if !holds_own_tracks(&tx, playlist_id)? {
            return Ok(None);
        }
        if !track_ids.is_empty() {
            let mut delete =
                tx.prepare("DELETE FROM playlist_item WHERE playlist_id = ?1 AND track_id = ?2")?;
            for &track_id in track_ids {
                delete.execute(params![playlist_id, track_id])?;
            }
        }
        tx.commit()?;
        self.playlist(playlist_id)
    }

    /// Moves tracks inside a playlist. The tracks the library shows move among themselves, and one
    /// from a folder that is left out keeps its place. `false` when there is no such playlist.
    pub fn move_tracks_in_playlist(
        &mut self,
        playlist_id: i64,
        track_ids: &[i64],
        to: PlaylistMove,
    ) -> Result<bool, DbError> {
        let tx = self.connection.transaction()?;
        if !holds_own_tracks(&tx, playlist_id)? {
            return Ok(false);
        }
        let order = playlist_order(&tx, playlist_id)?;
        let shown: Vec<i64> = order
            .iter()
            .filter(|(_, shown)| *shown)
            .map(|(id, _)| *id)
            .collect();
        let mut moved = move_tracks(&shown, track_ids, to).into_iter();
        {
            let mut place = tx.prepare(
                "UPDATE playlist_item SET position = ?3
                 WHERE playlist_id = ?1 AND track_id = ?2 AND position <> ?3",
            )?;
            for (position, (id, shown)) in order.into_iter().enumerate() {
                let id = if shown {
                    moved.next().unwrap_or(id)
                } else {
                    id
                };
                place.execute(params![playlist_id, id, position as i64])?;
            }
        }
        tx.commit()?;
        Ok(true)
    }

    /// Playlists a single track belongs to, in sidebar display order.
    pub fn playlists_for_track(&self, track_id: i64) -> Result<Vec<TrackPlaylist>, DbError> {
        let mut by_track = playlists_by_track_ids(&self.connection, &[track_id])?;
        Ok(by_track.remove(&track_id).unwrap_or_default())
    }
}

pub(crate) fn playlists_by_track_ids(
    connection: &Connection,
    track_ids: &[i64],
) -> Result<HashMap<i64, Vec<TrackPlaylist>>, DbError> {
    if track_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let has_any: bool = connection
        .prepare_cached("SELECT EXISTS(SELECT 1 FROM playlist_item LIMIT 1)")?
        .query_row([], |row| row.get(0))?;
    if !has_any {
        return Ok(HashMap::new());
    }

    let mut unique = Vec::new();
    let mut seen = HashSet::new();
    for &id in track_ids {
        if seen.insert(id) {
            unique.push(id);
        }
    }

    let mut map: HashMap<i64, Vec<TrackPlaylist>> = HashMap::new();
    for chunk in unique.chunks(500) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|idx| format!("?{idx}")).collect();
        let sql = format!(
            "SELECT ci.track_id, c.id, c.name
             FROM playlist_item ci
             JOIN playlist c ON c.id = ci.playlist_id
             WHERE ci.track_id IN ({})
             ORDER BY c.position ASC, c.id ASC",
            placeholders.join(", ")
        );
        let mut stmt = connection.prepare(&sql)?;
        let mut rows = stmt.query(params_from_iter(chunk.iter().copied()))?;
        while let Some(row) = rows.next()? {
            let track_id: i64 = row.get(0)?;
            map.entry(track_id).or_default().push(TrackPlaylist {
                id: row.get(1)?,
                name: row.get(2)?,
            });
        }
    }
    Ok(map)
}

pub(crate) fn populate_track_playlists(
    connection: &Connection,
    tracks: &mut [TrackRow],
) -> Result<(), DbError> {
    if tracks.is_empty() {
        return Ok(());
    }
    let has_any: bool = connection
        .prepare_cached("SELECT EXISTS(SELECT 1 FROM playlist_item LIMIT 1)")?
        .query_row([], |row| row.get(0))?;
    if !has_any {
        for track in tracks {
            track.playlists.clear();
        }
        return Ok(());
    }
    let track_ids: Vec<i64> = tracks.iter().map(|track| track.track_id).collect();
    let mut by_track = playlists_by_track_ids(connection, &track_ids)?;
    for track in tracks {
        track.playlists = by_track.remove(&track.track_id).unwrap_or_default();
    }
    Ok(())
}

/// Gives each row its place in the playlist, counted from 1 over the tracks the library shows,
/// whatever the rows are sorted or filtered by.
pub(crate) fn populate_positions(
    connection: &Connection,
    playlist_id: i64,
    tracks: &mut [TrackRow],
) -> Result<(), DbError> {
    let places: HashMap<i64, u32> = playlist_order(connection, playlist_id)?
        .into_iter()
        .filter(|(_, shown)| *shown)
        .map(|(id, _)| id)
        .zip(1..)
        .collect();
    for track in tracks {
        track.playlist_position = places.get(&track.track_id).copied();
    }
    Ok(())
}

use std::collections::{HashMap, HashSet};

use resonance_core::filter::{FilterTerm, terms_from_key, terms_key};
use resonance_core::playlist_undo::PlaylistEdit;
use resonance_core::playlists::{
    NodeMoveError, NodePlace, PlaylistMove, PlaylistNode, free_playlist_name, move_node,
    move_tracks, normalise_playlist_name, remove_folder, tree_order,
};
use resonance_core::search::FilterPill;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params, params_from_iter};

use crate::playlist_undo::Edited;
use crate::{Database, DbError, TrackRow, search};

/// A playlist as the sidebar lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSummary {
    pub id: i64,
    pub name: String,
    /// Its place among the items in the same folder.
    pub position: i64,
    /// The folder it is in, or `None` at the top level.
    pub parent_id: Option<i64>,
    /// How many folders it is inside.
    pub depth: u32,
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
    /// Playlists and other folders, never tracks.
    Folder { open: bool },
}

impl PlaylistSummary {
    /// Missing for a smart playlist, whose matches change with the library.
    pub fn track_count(&self) -> Option<u32> {
        match self.contents {
            PlaylistContents::Tracks { track_count }
            | PlaylistContents::Mirror { track_count, .. } => Some(track_count),
            PlaylistContents::Smart(_) | PlaylistContents::Folder { .. } => None,
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self.contents, PlaylistContents::Folder { .. })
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
        p.terms,
        p.parent_id,
        p.folder,
        p.open
    FROM playlist p";

fn pill_name(pill: FilterPill) -> Option<&'static str> {
    match pill {
        FilterPill::All => None,
        FilterPill::Favourites => Some("favourites"),
        FilterPill::Recent => Some("recent"),
        FilterPill::Analysed => Some("analysed"),
        FilterPill::Unanalysed => Some("unanalysed"),
        FilterPill::NeedsCheck => Some("needs_check"),
        FilterPill::ToReview => Some("to_review"),
        FilterPill::NotLookedUp => Some("not_looked_up"),
        FilterPill::NoMatch => Some("no_match"),
        FilterPill::TagsDone => Some("tags_done"),
    }
}

fn pill_from_name(name: Option<&str>) -> FilterPill {
    match name {
        Some("favourites") => FilterPill::Favourites,
        Some("recent") => FilterPill::Recent,
        Some("analysed") => FilterPill::Analysed,
        Some("unanalysed") => FilterPill::Unanalysed,
        Some("needs_check") => FilterPill::NeedsCheck,
        Some("to_review") => FilterPill::ToReview,
        Some("not_looked_up") => FilterPill::NotLookedUp,
        Some("no_match") => FilterPill::NoMatch,
        Some("tags_done") => FilterPill::TagsDone,
        _ => FilterPill::All,
    }
}

fn playlist_summary(row: &Row<'_>) -> rusqlite::Result<PlaylistSummary> {
    let track_count = row.get(3)?;
    let external_library_id: Option<i64> = row.get(4)?;
    let terms: Option<String> = row.get(7)?;
    let folder: bool = row.get(9)?;
    let contents = match (terms, external_library_id) {
        _ if folder => PlaylistContents::Folder { open: row.get(10)? },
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
        parent_id: row.get(8)?,
        depth: 0,
        contents,
    })
}

/// Whether another item than `except` in the same folder has the name.
pub(crate) fn name_taken(
    connection: &Connection,
    name: &str,
    parent: Option<i64>,
    except: Option<i64>,
) -> Result<bool, rusqlite::Error> {
    connection
        .prepare_cached(
            "SELECT EXISTS (
                 SELECT 1 FROM playlist WHERE name = ?1 AND parent_id IS ?2 AND id IS NOT ?3
             )",
        )?
        .query_row(params![name, parent, except], |row| row.get(0))
}

/// `base`, or the first numbered name after it that is free in the folder.
pub(crate) fn free_name(
    connection: &Connection,
    base: &str,
    parent: Option<i64>,
    except: Option<i64>,
) -> Result<String, DbError> {
    Ok(free_playlist_name(base, |name| {
        name_taken(connection, name, parent, except)
    })?)
}

/// The place after the last item in the folder.
pub(crate) fn next_position(connection: &Connection, parent: Option<i64>) -> Result<i64, DbError> {
    Ok(connection.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist WHERE parent_id IS ?1",
        [parent],
        |row| row.get(0),
    )?)
}

/// Every item with its folder, the items in each folder in their order.
fn tree(connection: &Connection) -> Result<Vec<PlaylistNode>, DbError> {
    Ok(connection
        .prepare_cached("SELECT id, parent_id, folder FROM playlist ORDER BY position, id")?
        .query_map([], |row| {
            Ok(PlaylistNode {
                id: row.get(0)?,
                parent: row.get(1)?,
                folder: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// Writes each item's folder and place from `nodes`. An item that lands in a folder where its
/// name is taken gets a number.
fn write_tree(tx: &Transaction<'_>, nodes: &[PlaylistNode]) -> Result<(), DbError> {
    let mut places: HashMap<Option<i64>, i64> = HashMap::new();
    let mut current = tx.prepare("SELECT name, parent_id, position FROM playlist WHERE id = ?1")?;
    let mut place =
        tx.prepare("UPDATE playlist SET name = ?2, parent_id = ?3, position = ?4 WHERE id = ?1")?;
    for node in nodes {
        let position = places.entry(node.parent).or_insert(0);
        let (name, parent, was): (String, Option<i64>, i64) =
            current.query_row([node.id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        if parent != node.parent || was != *position {
            let name = if parent == node.parent {
                name
            } else {
                free_name(tx, &name, node.parent, Some(node.id))?
            };
            place.execute(params![node.id, name, node.parent, *position])?;
        }
        *position += 1;
    }
    Ok(())
}

/// Checks that a new item can go into `parent`.
fn known_folder(connection: &Connection, parent: Option<i64>) -> Result<(), DbError> {
    let Some(parent) = parent else {
        return Ok(());
    };
    let folder: Option<bool> = connection
        .query_row(
            "SELECT folder FROM playlist WHERE id = ?1",
            [parent],
            |row| row.get(0),
        )
        .optional()?;
    match folder {
        Some(true) => Ok(()),
        Some(false) => Err(NodeMoveError::NotAFolder.into()),
        None => Err(NodeMoveError::Missing.into()),
    }
}

/// How many folders the item is inside.
fn depth_of(connection: &Connection, parent: Option<i64>) -> Result<u32, DbError> {
    let mut depth = 0;
    let mut at = parent;
    let mut up = connection.prepare_cached("SELECT parent_id FROM playlist WHERE id = ?1")?;
    while let Some(id) = at {
        depth += 1;
        // Stop on a tree that loops, which the moves never make.
        if depth > 10_000 {
            break;
        }
        at = up.query_row([id], |row| row.get(0)).optional()?.flatten();
    }
    Ok(depth)
}

/// Whether the playlist is there, and an error when the user can't change its tracks.
fn holds_own_tracks(connection: &Connection, playlist_id: i64) -> Result<bool, DbError> {
    let kind: Option<(bool, bool, bool)> = connection
        .query_row(
            "SELECT external_library_id IS NOT NULL, terms IS NOT NULL, folder
             FROM playlist WHERE id = ?1",
            [playlist_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    match kind {
        None => Ok(false),
        Some((_, _, true)) => Err(DbError::PlaylistFolder),
        Some((true, _, _)) => Err(DbError::MirrorPlaylist),
        Some((_, true, _)) => Err(DbError::SmartPlaylist),
        Some((false, false, false)) => Ok(true),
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
    // This runs before playlists had folders, so it can't use the queries that know them.
    let mut taken = tx.prepare("SELECT EXISTS (SELECT 1 FROM playlist WHERE name = ?1)")?;
    for (id, name) in views {
        let name = free_playlist_name(&name, |name| {
            taken.query_row([name], |row| row.get::<_, bool>(0))
        })?;
        tx.execute(
            "INSERT INTO playlist (name, position, created_ns, search, pill, terms)
             SELECT ?2, (SELECT COALESCE(MAX(position) + 1, 0) FROM playlist), created_ns,
                 search, pill, terms
             FROM smart_view WHERE id = ?1",
            params![id, name],
        )?;
    }
    drop(taken);
    tx.execute("DROP TABLE smart_view", [])?;
    Ok(())
}

impl Database {
    /// Every playlist and folder in sidebar order: each folder before what it holds.
    pub fn playlists(&self) -> Result<Vec<PlaylistSummary>, DbError> {
        let mut stmt = self
            .connection
            .prepare(&format!("{SELECT_PLAYLIST} ORDER BY p.position, p.id"))?;
        let mut by_id: HashMap<i64, PlaylistSummary> = stmt
            .query_map([], playlist_summary)?
            .map(|row| row.map(|summary| (summary.id, summary)))
            .collect::<Result<_, _>>()?;
        Ok(tree_order(&tree(&self.connection)?)
            .into_iter()
            .filter_map(|(id, depth)| {
                by_id
                    .remove(&id)
                    .map(|summary| PlaylistSummary { depth, ..summary })
            })
            .collect())
    }

    pub fn playlist(&self, playlist_id: i64) -> Result<Option<PlaylistSummary>, DbError> {
        let mut stmt = self
            .connection
            .prepare(&format!("{SELECT_PLAYLIST} WHERE p.id = ?1"))?;
        let Some(summary) = stmt.query_row([playlist_id], playlist_summary).optional()? else {
            return Ok(None);
        };
        let depth = depth_of(&self.connection, summary.parent_id)?;
        Ok(Some(PlaylistSummary { depth, ..summary }))
    }

    fn known_playlist(&self, playlist_id: i64) -> Result<PlaylistSummary, DbError> {
        self.playlist(playlist_id)?
            .ok_or(DbError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Creates an empty playlist at the end of a folder, or of the top level.
    pub fn create_playlist(
        &mut self,
        name: &str,
        parent: Option<i64>,
    ) -> Result<PlaylistSummary, DbError> {
        self.add_playlist(name, parent, None, false)
    }

    /// Creates an empty folder at the end of a folder, or of the top level.
    pub fn create_playlist_folder(
        &mut self,
        name: &str,
        parent: Option<i64>,
    ) -> Result<PlaylistSummary, DbError> {
        self.add_playlist(name, parent, None, true)
    }

    /// Saves filters as a smart playlist at the end of the list.
    pub fn create_smart_playlist(
        &mut self,
        name: &str,
        filters: &SmartFilters,
    ) -> Result<PlaylistSummary, DbError> {
        self.add_playlist(name, None, Some(filters), false)
    }

    fn add_playlist(
        &mut self,
        name: &str,
        parent: Option<i64>,
        filters: Option<&SmartFilters>,
        folder: bool,
    ) -> Result<PlaylistSummary, DbError> {
        let name = normalise_playlist_name(name)?;
        let edit = if filters.is_some() {
            PlaylistEdit::SaveSmart
        } else {
            PlaylistEdit::Create
        };
        let id = self.edit_playlists(&[], |tx| {
            known_folder(tx, parent)?;
            if name_taken(tx, &name, parent, None)? {
                return Err(DbError::DuplicatePlaylistName { name });
            }
            let search = filters
                .and_then(|filters| filters.search.as_deref())
                .map(str::trim)
                .filter(|text| !text.is_empty());
            tx.execute(
            "INSERT INTO playlist (name, position, created_ns, search, pill, terms, parent_id, folder)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                &name,
                next_position(tx, parent)?,
                search::now_unix_ns(),
                search,
                filters.and_then(|filters| pill_name(filters.pill)),
                filters.map(|filters| terms_key(&filters.terms)),
                parent,
                folder,
            ],
        )?;
            let id = tx.last_insert_rowid();
            Ok(Edited {
                value: id,
                playlist_id: id,
                edit,
            })
        })?;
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
        if original.is_folder() {
            return Err(DbError::PlaylistFolder);
        }
        let id = self.edit_playlists(&[], |tx| {
            tx.execute(
                "UPDATE playlist SET position = position + 1
                 WHERE parent_id IS ?1 AND position > ?2",
                params![original.parent_id, original.position],
            )?;
            tx.execute(
                "INSERT INTO playlist (name, position, created_ns, search, pill, terms, parent_id)
                 SELECT ?2, position + 1, ?3, search, pill, terms, parent_id
                 FROM playlist WHERE id = ?1",
                params![
                    playlist_id,
                    free_name(tx, &original.name, original.parent_id, None)?,
                    search::now_unix_ns()
                ],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO playlist_item (playlist_id, track_id, position, added_ns)
                 SELECT ?2, track_id, position, added_ns FROM playlist_item WHERE playlist_id = ?1",
                [playlist_id, id],
            )?;
            Ok(Edited {
                value: id,
                playlist_id: id,
                edit: PlaylistEdit::Duplicate,
            })
        })?;
        self.playlist(id)
    }

    /// Renames a playlist or folder, returning `None` if none has `playlist_id`.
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
        if name_taken(
            &self.connection,
            &name,
            playlist.parent_id,
            Some(playlist_id),
        )? {
            return Err(DbError::DuplicatePlaylistName { name });
        }
        self.edit_playlists(&[], |tx| {
            tx.execute(
                "UPDATE playlist SET name = ?2 WHERE id = ?1",
                params![playlist_id, &name],
            )?;
            Ok(Edited {
                value: (),
                playlist_id,
                edit: PlaylistEdit::Rename {
                    from: playlist.name,
                },
            })
        })?;
        self.playlist(playlist_id)
    }

    /// Moves a playlist or folder in the sidebar. One that lands in a folder where its name is
    /// taken gets a number.
    pub fn move_playlist(&mut self, playlist_id: i64, to: NodePlace) -> Result<(), DbError> {
        self.edit_playlists(&[], |tx| {
            let nodes = move_node(&tree(tx)?, playlist_id, to)?;
            write_tree(tx, &nodes)?;
            Ok(Edited {
                value: (),
                playlist_id,
                edit: PlaylistEdit::Move,
            })
        })
    }

    /// Opens or closes a folder in the sidebar. `false` when there is no such folder.
    pub fn set_playlist_folder_open(
        &mut self,
        folder_id: i64,
        open: bool,
    ) -> Result<bool, DbError> {
        let changed = self.connection.execute(
            "UPDATE playlist SET open = ?2 WHERE id = ?1 AND folder = 1",
            params![folder_id, open],
        )?;
        Ok(changed > 0)
    }

    /// Deletes a playlist without modifying tracks or files on disk, with undo. Deleting a mirror
    /// stops following its playlist, and the playlist file stays as it is; that asks first
    /// instead of having undo. What a deleted folder held takes its place.
    pub fn delete_playlist(&mut self, playlist_id: i64) -> Result<bool, DbError> {
        let found: Option<(Option<i64>, bool)> = self
            .connection
            .query_row(
                "SELECT external_library_id, folder FROM playlist WHERE id = ?1",
                [playlist_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match found {
            None => Ok(false),
            Some((Some(library), _)) => {
                let tx = self.connection.transaction()?;
                tx.execute("DELETE FROM playlist WHERE id = ?1", [playlist_id])?;
                tx.execute("DELETE FROM external_library WHERE id = ?1", [library])?;
                tx.commit()?;
                Ok(true)
            }
            Some((None, folder)) => self.edit_playlists(&[playlist_id], |tx| {
                if folder {
                    let nodes = remove_folder(&tree(tx)?, playlist_id);
                    write_tree(tx, &nodes)?;
                }
                let changed = tx.execute("DELETE FROM playlist WHERE id = ?1", [playlist_id])?;
                Ok(Edited {
                    value: changed > 0,
                    playlist_id,
                    edit: PlaylistEdit::Delete,
                })
            }),
        }
    }

    /// Adds tracks to the end of a playlist in the order given. One it already holds stays where
    /// it is.
    pub fn add_tracks_to_playlist(
        &mut self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let found = self.edit_playlists(&[playlist_id], |tx| {
            let found = holds_own_tracks(tx, playlist_id)?;
            if found && !track_ids.is_empty() {
                add_tracks(tx, playlist_id, track_ids)?;
            }
            Ok(Edited {
                value: found,
                playlist_id,
                edit: PlaylistEdit::AddTracks,
            })
        })?;
        if !found {
            return Ok(None);
        }
        self.playlist(playlist_id)
    }

    /// Removes tracks from a playlist without deleting the tracks themselves.
    pub fn remove_tracks_from_playlist(
        &mut self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<Option<PlaylistSummary>, DbError> {
        let found = self.edit_playlists(&[playlist_id], |tx| {
            let found = holds_own_tracks(tx, playlist_id)?;
            if found {
                let mut delete = tx.prepare(
                    "DELETE FROM playlist_item WHERE playlist_id = ?1 AND track_id = ?2",
                )?;
                for &track_id in track_ids {
                    delete.execute(params![playlist_id, track_id])?;
                }
            }
            Ok(Edited {
                value: found,
                playlist_id,
                edit: PlaylistEdit::RemoveTracks,
            })
        })?;
        if !found {
            return Ok(None);
        }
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
        self.edit_playlists(&[playlist_id], |tx| {
            let found = holds_own_tracks(tx, playlist_id)?;
            if found {
                move_in_playlist(tx, playlist_id, track_ids, to)?;
            }
            Ok(Edited {
                value: found,
                playlist_id,
                edit: PlaylistEdit::MoveTracks,
            })
        })
    }
    /// Playlists a single track belongs to, in sidebar display order.
    pub fn playlists_for_track(&self, track_id: i64) -> Result<Vec<TrackPlaylist>, DbError> {
        let mut by_track = playlists_by_track_ids(&self.connection, &[track_id])?;
        Ok(by_track.remove(&track_id).unwrap_or_default())
    }
}

/// Adds tracks to the end of a playlist in the order given. One it already holds stays where it
/// is.
fn add_tracks(tx: &Transaction<'_>, playlist_id: i64, track_ids: &[i64]) -> Result<(), DbError> {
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
        let inserted = insert.execute(params![playlist_id, track_id, next_position, added_ns])?;
        if inserted > 0 {
            next_position += 1;
        }
    }
    Ok(())
}

fn move_in_playlist(
    tx: &Transaction<'_>,
    playlist_id: i64,
    track_ids: &[i64],
    to: PlaylistMove,
) -> Result<(), DbError> {
    let order = playlist_order(tx, playlist_id)?;
    let shown: Vec<i64> = order
        .iter()
        .filter(|(_, shown)| *shown)
        .map(|(id, _)| *id)
        .collect();
    let mut moved = move_tracks(&shown, track_ids, to).into_iter();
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
    Ok(())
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

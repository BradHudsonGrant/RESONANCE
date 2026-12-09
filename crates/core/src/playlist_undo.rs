//! Undo for playlist edits. Each edit records the playlists it changed as they were before and
//! after it, and an undo puts the before back only while they are still as the edit left them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Where a playlist or folder sits and what it is, without its tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub name: String,
    pub parent: Option<i64>,
    pub position: i64,
    pub folder: bool,
    pub created_ns: i64,
    /// A smart playlist's filters, kept as stored so a deleted one comes back the same.
    pub search: Option<String>,
    pub pill: Option<String>,
    pub terms: Option<String>,
}

/// A track in a playlist, with its place and when it was added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistTrack {
    pub track_id: i64,
    pub position: i64,
    pub added_ns: i64,
}

/// A playlist at one moment. `entry` is `None` when it was not there. `tracks` is `None` when
/// the edit did not touch them, and otherwise holds the tracks the edit added, removed or moved,
/// as they were at that moment: one missing from the list was not in the playlist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistSide {
    pub entry: Option<PlaylistEntry>,
    pub tracks: Option<Vec<PlaylistTrack>>,
}

/// Every playlist's entry, and the tracks of the playlists an edit can change, at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistSnapshot {
    pub entries: BTreeMap<i64, PlaylistEntry>,
    pub tracks: BTreeMap<i64, Vec<PlaylistTrack>>,
}

/// One playlist an edit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistChange {
    pub playlist_id: i64,
    pub before: PlaylistSide,
    pub after: PlaylistSide,
}

/// The playlists that differ between two snapshots, in id order. A playlist that was made or
/// deleted held no tracks on the side where it was missing.
pub fn playlist_changes(
    before: &PlaylistSnapshot,
    after: &PlaylistSnapshot,
) -> Vec<PlaylistChange> {
    let ids: BTreeSet<i64> = before
        .entries
        .keys()
        .chain(after.entries.keys())
        .chain(before.tracks.keys())
        .chain(after.tracks.keys())
        .copied()
        .collect();
    ids.into_iter()
        .filter_map(|playlist_id| {
            let recorded =
                before.tracks.contains_key(&playlist_id) || after.tracks.contains_key(&playlist_id);
            let side = |snapshot: &PlaylistSnapshot| {
                let entry = snapshot.entries.get(&playlist_id).cloned();
                let tracks = match (snapshot.tracks.get(&playlist_id), &entry) {
                    (Some(tracks), Some(_)) => Some(tracks.clone()),
                    _ if recorded => Some(Vec::new()),
                    _ => None,
                };
                PlaylistSide { entry, tracks }
            };
            let mut change = PlaylistChange {
                playlist_id,
                before: side(before),
                after: side(after),
            };
            // Only the tracks whose place changed are kept, so an edit to a long playlist stays
            // small.
            if let (Some(was), Some(is)) = (&change.before.tracks, &change.after.tracks) {
                let places = |tracks: &[PlaylistTrack]| -> BTreeMap<i64, PlaylistTrack> {
                    tracks
                        .iter()
                        .map(|track| (track.track_id, *track))
                        .collect()
                };
                let (was_at, is_at) = (places(was), places(is));
                let moved = |track: &&PlaylistTrack| {
                    was_at.get(&track.track_id) != is_at.get(&track.track_id)
                };
                let was: Vec<_> = was.iter().filter(moved).copied().collect();
                let is: Vec<_> = is.iter().filter(moved).copied().collect();
                change.before.tracks = Some(was);
                change.after.tracks = Some(is);
            }
            (change.before != change.after).then_some(change)
        })
        .collect()
}

/// Why an undo can no longer be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistUndoRefusal {
    /// The edit is not one that stands: it was undone already, or there is no such edit.
    NotApplied,
    /// The playlist the edit changed has been deleted since.
    Gone { name: String },
    /// The playlist has been changed since, by an edit that is still in place.
    Changed { name: String },
    /// Another item in the folder it goes back to has its name now.
    NameTaken { name: String },
}

impl fmt::Display for PlaylistUndoRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotApplied => f.write_str("This change has been undone already."),
            Self::Gone { name } => {
                write!(f, "{name} has been deleted since, so this can't be undone.")
            }
            Self::Changed { name } => {
                write!(f, "{name} has changed since. Undo the later changes first.")
            }
            Self::NameTaken { name } => write!(
                f,
                "Another playlist in that folder is called {name} now, so this can't be undone."
            ),
        }
    }
}

impl std::error::Error for PlaylistUndoRefusal {}

/// The tracks an undo of the change puts back.
pub fn touched_tracks(change: &PlaylistChange) -> BTreeSet<i64> {
    change
        .before
        .tracks
        .iter()
        .chain(change.after.tracks.iter())
        .flatten()
        .map(|track| track.track_id)
        .collect()
}

/// Whether one playlist can be put back as it was before the edit. `now` is how it is now, with
/// all its tracks where the edit recorded some. `holds_others` says whether a folder the undo
/// would remove holds items that are not part of the edit.
pub fn check_undo(
    change: &PlaylistChange,
    now: &PlaylistSide,
    holds_others: bool,
) -> Result<(), PlaylistUndoRefusal> {
    let name = || {
        change
            .after
            .entry
            .as_ref()
            .or(change.before.entry.as_ref())
            .map_or_else(|| "The playlist".to_owned(), |entry| entry.name.clone())
    };
    match (&change.after.entry, &now.entry) {
        (Some(_), None) => return Err(PlaylistUndoRefusal::Gone { name: name() }),
        (after, now) if after != now => {
            return Err(PlaylistUndoRefusal::Changed { name: name() });
        }
        _ => {}
    }
    if let Some(after) = &change.after.tracks {
        let touched = touched_tracks(change);
        let now: Vec<PlaylistTrack> = now
            .tracks
            .iter()
            .flatten()
            .filter(|track| touched.contains(&track.track_id))
            .copied()
            .collect();
        if *after != now {
            return Err(PlaylistUndoRefusal::Changed { name: name() });
        }
    }
    if change.before.entry.is_none() && holds_others {
        return Err(PlaylistUndoRefusal::Changed { name: name() });
    }
    Ok(())
}

/// What the user did, for the words in the history and the activity line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistEdit {
    AddTracks,
    RemoveTracks,
    MoveTracks,
    Create,
    SaveSmart,
    Duplicate,
    Rename { from: String },
    Move,
    Delete,
}

fn track_count(count: usize) -> String {
    match count {
        1 => "1 track".to_owned(),
        count => format!("{count} tracks"),
    }
}

/// The words for an edit of the playlist `playlist_id`, from what it changed.
pub fn edit_summary(edit: &PlaylistEdit, playlist_id: i64, changes: &[PlaylistChange]) -> String {
    let own = changes
        .iter()
        .find(|change| change.playlist_id == playlist_id);
    let entry = own.and_then(|change| change.after.entry.as_ref().or(change.before.entry.as_ref()));
    let name = entry.map_or("the playlist", |entry| entry.name.as_str());
    let kind = if entry.is_some_and(|entry| entry.folder) {
        "folder"
    } else if entry.is_some_and(|entry| entry.terms.is_some()) {
        "smart playlist"
    } else {
        "playlist"
    };
    let tracks = |side: fn(&PlaylistChange) -> &PlaylistSide| {
        own.and_then(|change| side(change).tracks.as_ref())
            .map_or(0, Vec::len)
    };
    let before = tracks(|change| &change.before);
    let after = tracks(|change| &change.after);
    match edit {
        PlaylistEdit::AddTracks => format!(
            "Added {} to {name}",
            track_count(after.saturating_sub(before))
        ),
        PlaylistEdit::RemoveTracks => format!(
            "Removed {} from {name}",
            track_count(before.saturating_sub(after))
        ),
        PlaylistEdit::MoveTracks => format!("Changed the order of {name}"),
        PlaylistEdit::Create | PlaylistEdit::SaveSmart => format!("Made the {kind} {name}"),
        PlaylistEdit::Duplicate => format!("Made {name}"),
        PlaylistEdit::Rename { from } => format!("Renamed {from} to {name}"),
        PlaylistEdit::Move => format!("Moved {name}"),
        PlaylistEdit::Delete => format!("Deleted the {kind} {name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, parent: Option<i64>, position: i64) -> PlaylistEntry {
        PlaylistEntry {
            name: name.to_owned(),
            parent,
            position,
            folder: false,
            created_ns: 1,
            search: None,
            pill: None,
            terms: None,
        }
    }

    fn track(track_id: i64, position: i64) -> PlaylistTrack {
        PlaylistTrack {
            track_id,
            position,
            added_ns: 7,
        }
    }

    fn snapshot(
        entries: &[(i64, PlaylistEntry)],
        tracks: &[(i64, Vec<PlaylistTrack>)],
    ) -> PlaylistSnapshot {
        PlaylistSnapshot {
            entries: entries.iter().cloned().collect(),
            tracks: tracks.iter().cloned().collect(),
        }
    }

    #[test]
    fn only_the_playlists_that_differ_are_changes() {
        let before = snapshot(
            &[(1, entry("Warm up", None, 0)), (2, entry("Peak", None, 1))],
            &[(1, vec![track(10, 0), track(11, 1)])],
        );
        let after = snapshot(
            &[(1, entry("Warm up", None, 0)), (2, entry("Peak", None, 1))],
            &[(1, vec![track(10, 0)])],
        );
        let changes = playlist_changes(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].playlist_id, 1);
        // Track 10 kept its place, so only track 11 is recorded.
        assert_eq!(changes[0].before.tracks, Some(vec![track(11, 1)]));
        assert_eq!(changes[0].after.tracks, Some(Vec::new()));
        assert_eq!(
            edit_summary(&PlaylistEdit::RemoveTracks, 1, &changes),
            "Removed 1 track from Warm up"
        );
    }

    #[test]
    fn a_deleted_playlist_keeps_its_tracks_and_a_made_one_starts_empty() {
        let before = snapshot(
            &[(1, entry("Warm up", None, 0))],
            &[(1, vec![track(10, 0)])],
        );
        let after = snapshot(&[(2, entry("Copy", None, 1))], &[(2, vec![track(10, 0)])]);
        let changes = playlist_changes(&before, &after);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].before.tracks, Some(vec![track(10, 0)]));
        assert_eq!(
            changes[0].after,
            PlaylistSide {
                entry: None,
                tracks: Some(Vec::new())
            }
        );
        assert_eq!(
            changes[1].before,
            PlaylistSide {
                entry: None,
                tracks: Some(Vec::new())
            }
        );
        assert_eq!(
            edit_summary(&PlaylistEdit::Delete, 1, &changes),
            "Deleted the playlist Warm up"
        );
        assert_eq!(
            edit_summary(&PlaylistEdit::Duplicate, 2, &changes),
            "Made Copy"
        );
    }

    #[test]
    fn a_moved_playlist_records_its_neighbours_without_their_tracks() {
        let before = snapshot(
            &[
                (1, entry("A", None, 0)),
                (2, entry("B", None, 1)),
                (3, entry("C", None, 2)),
            ],
            &[],
        );
        let after = snapshot(
            &[
                (1, entry("A", None, 1)),
                (2, entry("B", None, 0)),
                (3, entry("C", None, 2)),
            ],
            &[],
        );
        let changes = playlist_changes(&before, &after);
        assert_eq!(
            changes
                .iter()
                .map(|change| change.playlist_id)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert!(changes.iter().all(|change| change.after.tracks.is_none()));
        assert_eq!(edit_summary(&PlaylistEdit::Move, 1, &changes), "Moved A");
    }

    fn change(before: PlaylistSide, after: PlaylistSide) -> PlaylistChange {
        PlaylistChange {
            playlist_id: 1,
            before,
            after,
        }
    }

    fn side(entry: Option<PlaylistEntry>, tracks: Option<Vec<PlaylistTrack>>) -> PlaylistSide {
        PlaylistSide { entry, tracks }
    }

    #[test]
    fn an_undo_applies_only_while_the_playlist_is_as_the_edit_left_it() {
        let removed = change(
            side(
                Some(entry("Warm up", None, 0)),
                Some(vec![track(10, 0), track(11, 1)]),
            ),
            side(Some(entry("Warm up", None, 0)), Some(vec![track(10, 0)])),
        );
        assert_eq!(check_undo(&removed, &removed.after, false), Ok(()));
        assert_eq!(
            check_undo(&removed, &side(None, Some(Vec::new())), false),
            Err(PlaylistUndoRefusal::Gone {
                name: "Warm up".to_owned()
            })
        );
        // A track added since doesn't stand in the way, but one the edit removed coming back does.
        assert_eq!(
            check_undo(
                &removed,
                &side(
                    Some(entry("Warm up", None, 0)),
                    Some(vec![track(10, 0), track(12, 1)])
                ),
                false
            ),
            Ok(())
        );
        assert_eq!(
            check_undo(
                &removed,
                &side(
                    Some(entry("Warm up", None, 0)),
                    Some(vec![track(10, 0), track(11, 5)])
                ),
                false
            ),
            Err(PlaylistUndoRefusal::Changed {
                name: "Warm up".to_owned()
            })
        );
        // Renaming it since doesn't touch its tracks, but the entry no longer matches.
        assert!(
            check_undo(
                &removed,
                &side(Some(entry("Opening", None, 0)), Some(vec![track(10, 0)])),
                false
            )
            .is_err()
        );
    }

    #[test]
    fn undoing_a_folder_made_needs_it_to_hold_nothing_else() {
        let mut folder = entry("Sets", None, 3);
        folder.folder = true;
        let made = change(
            side(None, Some(Vec::new())),
            side(Some(folder), Some(Vec::new())),
        );
        assert_eq!(check_undo(&made, &made.after, false), Ok(()));
        assert_eq!(
            check_undo(&made, &made.after, true),
            Err(PlaylistUndoRefusal::Changed {
                name: "Sets".to_owned()
            })
        );
        assert_eq!(
            edit_summary(&PlaylistEdit::Create, 1, std::slice::from_ref(&made)),
            "Made the folder Sets"
        );
    }

    #[test]
    fn the_words_name_the_edit() {
        let added = change(
            side(Some(entry("Warm up", None, 0)), Some(vec![track(10, 0)])),
            side(
                Some(entry("Warm up", None, 0)),
                Some(vec![track(10, 0), track(11, 1), track(12, 2)]),
            ),
        );
        let changes = [added];
        assert_eq!(
            edit_summary(&PlaylistEdit::AddTracks, 1, &changes),
            "Added 2 tracks to Warm up"
        );
        assert_eq!(
            edit_summary(&PlaylistEdit::MoveTracks, 1, &changes),
            "Changed the order of Warm up"
        );
        assert_eq!(
            edit_summary(
                &PlaylistEdit::Rename {
                    from: "Opening".to_owned()
                },
                1,
                &changes
            ),
            "Renamed Opening to Warm up"
        );
        assert_eq!(
            PlaylistUndoRefusal::Changed {
                name: "Warm up".to_owned()
            }
            .to_string(),
            "Warm up has changed since. Undo the later changes first."
        );
    }
}

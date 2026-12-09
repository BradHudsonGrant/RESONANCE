# 0040: Playlist edits in the operation journal

Date: 9 December 2026. Status: accepted. Follows [ADR 0027](0027-operation-steps-and-recovery.md) and [ADR 0039](0039-playlist-folders.md).

## Context

Removing a track from a playlist, deleting a playlist or dragging one into a folder could not be undone, and `Ctrl+Z` only knew changes to files ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270)). An order built over an evening could go with one slip. Playlist edits change only the database, so they need none of the steps, bin or recovery that file operations have. They do need one undo order with them: `Ctrl+Z` takes back the newest change of either kind.

## Decision

- A playlist edit is an `operation` row of kind `edit_playlists`, written as applied in the same transaction as the edit. It is never pending, so recovery has nothing to do for it. The history, the activity line and `Ctrl+Z` find it beside file operations, in the order the changes were made.
- The edit records each playlist or folder it changed, as it was before and after, in `operation_playlist` and `operation_playlist_item`. That covers its name, folder, place and filters, and the tracks the edit added, removed or moved, with their places and dates. Tracks that kept their place aren't recorded, so adding one track to a playlist of 5,000 records one row. The record is taken by comparing the playlists before and after the edit, so a move that renumbers its neighbours or a folder delete that moves its contents up records all of them. An edit that changed nothing isn't recorded.
- Undo puts the before back, in one transaction, only while what the edit changed is still as the edit left it: each playlist's name and place, and the tracks it recorded. A track added since doesn't stand in the way of undoing an earlier removal. Otherwise nothing changes and the undo says why: the playlist was deleted since, it was changed since (undo the later changes first), or another playlist in that folder has its name now. A removed track goes back to its old position, and a deleted playlist comes back with its id, tracks and place.
- The rules are in `crates/core/src/playlist_undo.rs`: what differs between two moments, whether an undo still applies, and the words for each edit (`Removed 1 track from Warm up`).
- Adding, removing and reordering tracks, making, duplicating, renaming, moving and deleting playlists and folders, and saving a smart playlist are recorded. Opening or closing a folder isn't an edit.
- With undo in place, deleting a playlist or folder no longer asks first. Stopping following a playlist file still asks: it drops the link to the file, which follows the rules of [ADR 0029](0029-external-library-adapters-and-m3u.md), and it isn't recorded.

## Costs

Deleting or duplicating a playlist records all its tracks, and reordering one records every track that moved. A track folded into another since the edit stays out when a deleted playlist comes back. SQLite can give a new playlist the id of the last one deleted, and undoing that delete then says the playlist has changed since.

## What would change it

Redo, or edits made by other apps through M11's adapters, which would need the journal to tell whose change it was.

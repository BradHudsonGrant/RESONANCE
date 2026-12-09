# 0039: Playlist folders in the playlist table

Date: 8 December 2026. Status: accepted. Follows [ADR 0038](0038-one-kind-of-playlist.md).

## Context

DJs keep hundreds of playlists, grouped by gig, year or genre, so the sidebar needs folders ([#259](https://github.com/BradHudsonGrant/RESONANCE/issues/259)). In rekordbox a folder and a playlist sit side by side in one order, and its folders have to map onto ours in M11.

## Decision

- A folder is a row of `playlist` with `folder` set. `parent_id` names the folder an item is in, and `position` is its place among the items in that folder. Playlists and folders inside one folder share that order, as in rekordbox.
- A folder holds no tracks and no filters. Commands that change tracks refuse it.
- A name has to be free only inside its folder, through a unique index on the folder and the name. Moving an item into a folder where its name is taken gives it a number, as duplicating does. Asking first would stop a drag halfway.
- Deleting a folder moves what it held up one level, into the folder's place. Nothing is deleted with it.
- Whether a folder is open is kept in the library, beside the folder, so it comes back as it was left.
- The rules for a move are in `crates/core/src/playlists.rs` (`move_node`, `remove_folder`, `tree_order`). A move writes the place of every item it changes. A folder never goes inside itself.
- The core sends the list in sidebar order, each folder before what it holds, with how deep each item is. The sidebar only hides what closed folders hold.

## What follows from it

- 256 playlists in 44 folders list in 1.6 ms on a development build.
- Track rows and the inspector name a playlist without its folder, so two playlists with the same name in different folders read the same there.
- Moves and deletes can't be undone yet ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270)).

## What would change it

Folders that hold tracks of their own, as Serato's crates do. Today a folder only holds playlists.

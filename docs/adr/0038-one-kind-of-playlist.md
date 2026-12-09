# 0038: One kind of playlist

Date: 8 December 2026. Status: accepted. Follows [ADR 0036](0036-one-library-with-modes.md).

## Context

The sidebar had three lists: Collections, Playlists (collections that followed an M3U file) and Smart views. DJs call all three playlists. A collection also had no order of its own to change, so a warm-up couldn't be put in the order it would be played.

## Decision

- `playlist` replaces `collection` and `smart_view`. A playlist holds tracks in order, follows another app's file, or holds filters. The sidebar has one list of them.
- A smart playlist is its filters. Opening one puts its search, pill and filters on the table, and changing them leaves it. It has no track count, because counting each one would run its filters every time the library changes.
- Positions are stored as whole numbers and written again for the whole playlist on each move. The rules for a move are in `crates/core/src/playlists.rs`.
- Tracks can only be moved while the playlist is in its own order with nothing filtered out. Anywhere else the row would not land where it was dropped.
- Library and playlists keep a sort each. A playlist opens in its own order however Library is sorted.
- Dragging rows follows the pointer. The desktop window handles files dropped on it, which takes the browser's own drag and drop away from the page on Windows.

## What follows from it

- The migration keeps collection IDs, because undo steps name them. A smart view whose name a collection already has gets a number, such as `Peak 2`.
- A move in a playlist of 100,000 tracks shows after about 0.2 s on the development laptop, reading the rows again included.
- Moves, adds and removes can't be undone yet ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270)).

## What would change it

Playlists with the same track in them twice. The key of `playlist_item` is the playlist and the track.

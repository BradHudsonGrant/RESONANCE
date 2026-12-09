# Journey and structure

This page is the target for the v0.7.0 overhaul ([ADR 0036](../adr/0036-one-library-with-modes.md)). It says what a DJ does in the app from first run to a recorded mix, where each part of that lives, and what each part is called. Where it disagrees with [ux.md](ux.md), [shell.md](shell.md), [library.md](library.md) or [prep.md](prep.md), this page wins, and the issue that builds each part brings those pages in line.

## Rules

- **One place for each job.** Every action has one home. The right-click menu and the search box are shortcuts to it, never a second version with other words.
- **One name for each thing**, from the table under [Names](#names), in every label, tooltip, notice and doc.
- **One status.** Ready is the only status a track has.
- **Modes change the tools, not the frame.** The sidebar, the search box, the selection, the player and the inspector header look and work the same in every mode and space.
- **Every click answers.** Anything that starts work shows in the activity line at once and says how it ended. Nothing needs a panel opened to find out.
- **Out of the way when not needed.** Popovers, menus and sheets close on a click outside or on Escape. Nothing has a Done button.
- **The DJ keeps their place.** The selected track stays through a sort, a change of space and any search that still finds it, and the app opens laid out as it was left ([#268](https://github.com/BradHudsonGrant/RESONANCE/issues/268), [#269](https://github.com/BradHudsonGrant/RESONANCE/issues/269), [#274](https://github.com/BradHudsonGrant/RESONANCE/issues/274)).
- **Everything can be undone or asks first.** Files, tags and playlists share one undo ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270)). Only what can't be undone asks.
- **Dragging is never the only way.** Whatever can be dragged can also be moved from a menu and with the keyboard.
- **Nothing that isn't used.** A control that does nothing in a space isn't shown there. A setting nobody changes isn't offered.

## The journey

| Step | What the DJ does | Where |
| --- | --- | --- |
| 1. Add music | Add music folder, once | The empty library, then Settings > Music folders |
| 2. Reading | Nothing. New tracks are read and fingerprinted on their own | Activity line: Reading new tracks |
| 3. Tags | Look up tags, review, save | Library in Tag mode, and the inspector's Tags tab |
| 4. Analysis | Analyse, check grids and keys | Library in Analyse mode, and the inspector's Analysis tab |
| 5. Playlists | Build, order and file playlists in folders, save filters as smart playlists | Library sidebar |
| 6. Mix | Mix this playlist, play, record | Mix |
| 7. Replay | Listen back, see what to practise | Replay |

Steps 2 to 4 can run on their own: the first run asks once whether to look up tags and analyse new tracks automatically, on by default. Analysis takes about 15 s a track, so it works on what the DJ is looking at first: the selected track, then the open playlist, then the tracks in view, then the rest from the newest to the oldest. A change of selection counts from the next track the job takes ([#260](https://github.com/BradHudsonGrant/RESONANCE/issues/260)).

A DJ who already has a library in rekordbox, Serato or Engine DJ can bring its playlists, folders, ratings, colours and cues in at step 1, read only ([#263](https://github.com/BradHudsonGrant/RESONANCE/issues/263), v0.8.0).

## Ready

Ready is the only status a track has ([#252](https://github.com/BradHudsonGrant/RESONANCE/issues/252)). It says in words what the track still needs, worst first: Missing file, Quality problem, Needs tags, Needs analysis, Check the grid, Duplicate. A track that needs nothing says Ready. Clicking a value opens the mode and inspector tab that fixes it. The modes filter on Ready and show its detail; nothing else in the app has a status of its own. What counts as each is under [Ready in library.md](library.md#ready).

## Layout

```
+--------------------------------------------------------------------------+
| mark RESONANCE      Analysing 12 of 340 · Finding beats     audio Settings|
+-------------+----------------------------------------+-------------------+
| Library     | Library            [Tag] [Analyse] act | header: art,      |
|  All tracks | search box                             | title, artist,    |
|  Recently   | pills and quick filters                | BPM key time      |
|  added      +----------------------------------------+ [Overview|Tags|   |
| Playlists + |                                        |  Analysis|File]   |
|  ...        |  table                                 |                   |
| Mix         |                                        |  tab content      |
| Replay      |                                        |                   |
+-------------+----------------------------------------+---------<->-------+
|  player bar                                                              |
+--------------------------------------------------------------------------+
```

The A to B dock is gone from Library. The inspector's left edge drags between 340 px and the smaller of 720 px and half the window, and a double click puts back the default from [ux.md](ux.md#window-sizes).

## Spaces and sidebar

Three spaces: Library, Mix and Replay, on `1` to `3`. Prep becomes Tag mode. Sets become playlists, shown on a timeline in M10. A space shows in the sidebar only once it works ([#261](https://github.com/BradHudsonGrant/RESONANCE/issues/261)).

The sidebar, from the top:

- **Library**: All tracks with the count, and Recently added (tracks added in the last 30 days).
- **Playlists**, with an add button: playlists and smart playlists, in folders nested to any depth. Folders start closed and stay open or closed as they were left. A name has to be free only inside its folder ([#259](https://github.com/BradHudsonGrant/RESONANCE/issues/259)). A playlist that mirrors an M3U or M3U8 file says so in its tooltip. Tracks dragged onto a playlist are added to it. Every playlist edit has Undo and none asks first, except Stop following an M3U file ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270)).
- **Mix** and **Replay**.
- The dot wave at the foot.

The MUSIC INTELLIGENCE / FOR DJS label and the Active set block go. The favourite star becomes a rating and a colour ([#256](https://github.com/BradHudsonGrant/RESONANCE/issues/256)). Collapsed, the rail shows Library, Playlists, Mix and Replay.

## Library

The header: the title (Library, or the playlist's name) with the count, then the Tag and Analyse buttons and the primary action on the right. Under it the search box, then the pills and quick filters, then the table.

### Modes

The library view is the default: the user's own columns, the quick filters, and the inspector on Overview. Two buttons in the header switch it into a mode, at most one at a time. Clicking the active one again goes back to the library.

| | Library (default) | Tag | Analyse |
| --- | --- | --- | --- |
| For | Finding and choosing tracks | Getting tags and covers right | Getting BPM, key, grid and energy right |
| Columns | The user's own, by default Artwork, Title, Artist, BPM, Key, Time, Ready | Adds Genre, Label, Year | Adds Energy, Grid confidence |
| Pills | All, then the quick filters | To review, Not looked up, No match, Done | Unanalysed, Needs a check, Analysed |
| Primary action | Add music folder | Look up tags (N) | Analyse (N) |
| Selection actions | Add to playlist, Preview blend (M7), Rename files, Move to bin | Look up tags, Save all, Edit tags, Rename files | Analyse, Save to tags |
| Inspector opens on | Overview | Tags | Analysis |

A mode's own columns sit after the user's and go when the mode is left, so the library's columns never change behind the user's back. Its pills filter on the Ready detail. The tab picked in the inspector stays as the selection moves. The mode is kept in the library database. The rules are in `crates/core/src/library_mode.rs`, and [library.md](library.md#modes) has the details.

The modes were tried in the browser on a fresh copy of the local fixtures, against tasks 2, 3 and 5 in [usability.md](../usability.md), before the rest was built ([#244](https://github.com/BradHudsonGrant/RESONANCE/issues/244)). What changed from the plan above:

- **The action works on the tracks in view.** Tasks 2 and 3 start in a playlist, and Look up tags (N) and Analyse (N) count and take only that playlist's tracks, so nothing has to be ticked first. Look up tags counts the tracks not looked up yet; a track with no match is looked up again from the selection.
- **Needs a check holds grids only.** A key can't be confirmed yet, so a low-confidence key would never leave the pill. It uses Ready's rule for Check the grid. Analysed holds every analysed track, checked or not.
- **A mode's columns never drop.** On a narrow table they are the reason for the mode, so the table scrolls instead. Energy leaves the default columns and comes with Analyse mode.
- **Finding a track by key and tempo needs no mode.** Task 5 is the plain library with `/key` and `/bpm`.
- **The plain library keeps Favourites and Recent** as its pills until rating replaces the star ([#256](https://github.com/BradHudsonGrant/RESONANCE/issues/256)) and Recently added moves to the sidebar ([#248](https://github.com/BradHudsonGrant/RESONANCE/issues/248)). Analysed and Unanalysed move to Analyse mode.
- **The selection actions don't change with the mode yet.** Tag mode's come with [#245](https://github.com/BradHudsonGrant/RESONANCE/issues/245).
- The keys are `T` for Tag and `A` for Analyse, from anywhere in Library outside a text field. The grid editor keeps `T` for tapping the tempo while it has focus.

Tag mode keeps everything Prep did: the statuses and their order from `crates/core/src/prep.rs`, the look-up progress strip, Show them first, and the review keys. `1` to `9` choose a match only while the Tags tab has focus, so they never clash with the space keys.

### Table

- Artwork is the first column by default, as it was in Prep, so a record can be spotted by its cover. The row being heard shows the sound-lines icon over its artwork, and hovering the artwork shows play.
- The Status column goes: playing shows on the artwork, selected on the row's mark, and analysed in Ready.
- Rating and Colour are columns, and the colour is a small mark, never a stripe or a coloured row.
- A missing file's row reads in Muted, with Relink in its menu and the File tab. Missing file and Duplicate are quick filters with counts while there are any ([#257](https://github.com/BradHudsonGrant/RESONANCE/issues/257)).
- # is not a Library column. In a playlist it is the track's position, and rows drag to reorder.
- The column menu has Fit columns and Keep columns fitted.

### Search box

One box for finding tracks, filtering and running actions. The placeholder is `Search tracks, or type / for filters and commands`. Text finds tracks across every text column. `/` starts a filter (`/bpm 125-132`, `/key 8A`, `/missing genre`). The name of an action (Analyse, Look up tags, Add music folder) offers to run it. Natural language arrives with [#228](https://github.com/BradHudsonGrant/RESONANCE/issues/228). The slash chips show only while the box has focus. In a playlist the box searches the playlist, with Search everywhere one click away.

## Inspector

### Header

Always at the top, whatever the tab: the artwork at 72 px, the title, the artist, then BPM, key and time in mono, the Ready value, the rating and colour, then Preview and a more button with the row menu. It doesn't scroll.

### Tabs

The tabs are Overview, Tags, Analysis and File, in that order. Inside each, the parts run in the order a DJ uses them.

| Tab | Parts, top to bottom |
| --- | --- |
| Overview | Details (Genre, Label, Release, Year), energy curve, audio traits, matches and what mixes next ([#226](https://github.com/BradHudsonGrant/RESONANCE/issues/226)), the user's own tags |
| Tags | Look-up state and Look up tags, with Use a release link and Find on Bandcamp or SoundCloud beside it; the evidence; the suggestions with Save all and Skip; the other matches; the cover choice; every tag, editable in place |
| Analysis | Tempo and key with provenance and Analyse; the beat grid editor with the waveform; phrases and proposed cues; loudness, range and true peak; Save to tags |
| File | Format and path with Show in folder, or Relink when the file is missing; quality flags; copies and versions with Keep this one for duplicates; Rename file; Replace file |

Edit tags as a sheet stays only for batch edits from the selection actions.

Save writes into the file at once by default, and the activity line says so with Undo. Settings can switch that to asking each time with the diff. There is no second kind of saved, and no Write edits button ([ADR 0037](../adr/0037-save-writes-the-file.md)). Edits still waiting from before are listed once with Write them now, and Settings keeps that button while any are left.

## Activity line

The Activity button goes. The middle of the top bar shows:

- The running job in words with its progress, such as `Analysing 12 of 340 · Night Drive · Finding beats`, with pause and cancel on hover. More than one job shows the first and `+1`.
- When an action ends, what happened, such as `Saved tags on 3 tracks`, with Undo where it applies, for a few seconds. An error stays until dismissed.
- Nothing, when nothing is happening.

Clicking it opens the history: running and finished jobs, and past operations with their undo. It closes on a click outside.

## Context menus

The app draws every menu. The system menu shows only in text fields.

| Right-click on | Menu |
| --- | --- |
| A track row | Preview, Preview blend (while another track plays, M7), Load to deck A or B (M7), Add to playlist, Look up tags, Analyse, Edit tags, Show in folder, Copy artist and title, Rating, Colour, Rename file, Move to bin. With several ticked, it acts on all of them and names the count. |
| A cell | The row menu, with the cell's filters first: Only tracks from this label, Hide this label |
| The table header | The column menu |
| Empty table space | Add music folder, Fit columns, Select all |
| A playlist | Open, Mix this playlist (M7), Rename, Duplicate, Export as M3U, Move up, Move down, Move to folder, Delete |
| A playlist folder | New playlist, New folder, Rename, Move up, Move down, Move to folder, Delete |
| Inspector artwork | Use a picture, Use the file's cover, Show larger |
| A waveform | Set a cue here, Set downbeat here (Analysis tab) |
| Anywhere else | Nothing |

`Shift+F10` and the menu key open the menu for the focused item.

## Blend preview

Arrives with the M7 engine ([#255](https://github.com/BradHudsonGrant/RESONANCE/issues/255)). While a track plays, Preview blend on another row grows the player bar into the two-waveform view the dock used, plays both beat-matched from their grids, mixed at the outgoing track's last phrase, and lets the mix point move. Stop blend, Escape or playing another track puts the normal player back.

## Mix and playlists

Mix shows the decks above the same table Library uses, with the playlists in the sidebar ([#254](https://github.com/BradHudsonGrant/RESONANCE/issues/254)). Mix this playlist, from a playlist's header or menu, opens Mix with the playlist in the table and as the Next queue. Building a playlist and playing it are two views of one list, so nothing has to be found twice.

## Settings

A page in the workspace, not a sheet. Sections on the left, a search box at the top that finds any setting and opens its section, and Escape or choosing a space closes it.

| Section | Holds |
| --- | --- |
| General | Theme, interface size ([#275](https://github.com/BradHudsonGrant/RESONANCE/issues/275)), key notation, keyboard shortcuts |
| Music folders | Folders and subfolders, watching, Check for changes |
| Tags and look-up | Write changes into files (always or ask), providers and keys, file name template, the field energy is written to |
| Analysis | Analyse new tracks automatically, the processor analysis runs on |
| Playback and audio | Where previews start, output device, exclusive output (M7) |
| Controllers | MIDI, gamepads and the Rane System One (M7) |
| Other DJ apps | Each library found, with Import playlists (v0.8.0) and its sync switch (M11) |
| About | Version, licences, the data folder with Open folder |

Quick filter recommendations move to the quick filters' own menu. Convert and repair presets move to Replace file, where they are used.

## Names

| Use | Not |
| --- | --- |
| Add music folder | Scan folder, Add source |
| Check for changes | Rescan |
| Reading new tracks (activity line only) | Identify, Hashing, Fingerprinting |
| Look up tags | Find a match, Find matches, Search online |
| Save, Save all, Save N changes | Accept, Accept all, Accept N changes |
| Use a release link | Not the right release?, Paste a release link |
| Analyse | Scan, Process |
| Playlist, smart playlist | Collection, smart view, crate, favourites, set (as a list) |
| Library, Tag, Analyse (the default view and the two modes) | Browse, Manage, Prep, Identify |
| Rating, colour | Favourite, star |
| Relink | Locate, Find file |
| Ready, Missing file, Quality problem, Needs tags, Needs analysis, Check the grid, Duplicate | Status, Analysed (as a status) |
| Activity line, history | Activity sheet, job queue |

## Issues

| Part | Issue |
| --- | --- |
| Grid editor waveform | [#233](https://github.com/BradHudsonGrant/RESONANCE/issues/233) |
| Saving suggestions in Prep | [#234](https://github.com/BradHudsonGrant/RESONANCE/issues/234) |
| Names | [#235](https://github.com/BradHudsonGrant/RESONANCE/issues/235) |
| Closing on a click outside | [#236](https://github.com/BradHudsonGrant/RESONANCE/issues/236) |
| Context menus | [#237](https://github.com/BradHudsonGrant/RESONANCE/issues/237) |
| Artwork, Status and # columns | [#238](https://github.com/BradHudsonGrant/RESONANCE/issues/238) |
| Fit columns | [#239](https://github.com/BradHudsonGrant/RESONANCE/issues/239) |
| Dock out of Library | [#240](https://github.com/BradHudsonGrant/RESONANCE/issues/240) |
| Activity line | [#241](https://github.com/BradHudsonGrant/RESONANCE/issues/241) |
| Inspector header and tabs | [#242](https://github.com/BradHudsonGrant/RESONANCE/issues/242) |
| Inspector resizing | [#243](https://github.com/BradHudsonGrant/RESONANCE/issues/243) |
| Tag and Analyse modes | [#244](https://github.com/BradHudsonGrant/RESONANCE/issues/244) |
| Tag mode in place of Prep | [#245](https://github.com/BradHudsonGrant/RESONANCE/issues/245) |
| Tags tab order | [#246](https://github.com/BradHudsonGrant/RESONANCE/issues/246) |
| Playlists | [#247](https://github.com/BradHudsonGrant/RESONANCE/issues/247) |
| Three spaces and the sidebar | [#248](https://github.com/BradHudsonGrant/RESONANCE/issues/248) |
| Settings page | [#249](https://github.com/BradHudsonGrant/RESONANCE/issues/249) |
| Search box | [#250](https://github.com/BradHudsonGrant/RESONANCE/issues/250) |
| First run | [#251](https://github.com/BradHudsonGrant/RESONANCE/issues/251) |
| Ready column | [#252](https://github.com/BradHudsonGrant/RESONANCE/issues/252) |
| Shortcuts sheet | [#253](https://github.com/BradHudsonGrant/RESONANCE/issues/253) |
| Rating and colour | [#256](https://github.com/BradHudsonGrant/RESONANCE/issues/256) |
| Duplicates and missing files | [#257](https://github.com/BradHudsonGrant/RESONANCE/issues/257) |
| Writing changes into files | [#258](https://github.com/BradHudsonGrant/RESONANCE/issues/258) |
| Playlist folders | [#259](https://github.com/BradHudsonGrant/RESONANCE/issues/259) |
| Analysis order | [#260](https://github.com/BradHudsonGrant/RESONANCE/issues/260) |
| Hiding spaces not built | [#261](https://github.com/BradHudsonGrant/RESONANCE/issues/261) |
| Usability task script | [#262](https://github.com/BradHudsonGrant/RESONANCE/issues/262) |
| Select all and Shift ranges | [#266](https://github.com/BradHudsonGrant/RESONANCE/issues/266) |
| Empty batch edits | [#267](https://github.com/BradHudsonGrant/RESONANCE/issues/267) |
| Keeping the selected track | [#268](https://github.com/BradHudsonGrant/RESONANCE/issues/268) |
| Keyboard between search, table and spaces | [#269](https://github.com/BradHudsonGrant/RESONANCE/issues/269) |
| Undo for playlist edits | [#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270) |
| Tooltips | [#271](https://github.com/BradHudsonGrant/RESONANCE/issues/271) |
| High contrast, focus ring and player errors | [#272](https://github.com/BradHudsonGrant/RESONANCE/issues/272) |
| Click areas in the table | [#273](https://github.com/BradHudsonGrant/RESONANCE/issues/273) |
| Opening the way it was left | [#274](https://github.com/BradHudsonGrant/RESONANCE/issues/274) |
| Interface size | [#275](https://github.com/BradHudsonGrant/RESONANCE/issues/275) |
| Importing playlists (v0.8.0) | [#263](https://github.com/BradHudsonGrant/RESONANCE/issues/263) |
| Mix with the library and playlists (v0.8.0) | [#254](https://github.com/BradHudsonGrant/RESONANCE/issues/254) |
| Blend preview (v0.8.0) | [#255](https://github.com/BradHudsonGrant/RESONANCE/issues/255) |

## Ideas not yet planned

- A played history from Mix, so "not played in the last month" is a filter.
- Pinning one track in the inspector to compare it with the selected one.
- Dragging a row straight onto a deck in Mix.

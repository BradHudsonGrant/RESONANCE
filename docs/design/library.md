# Library

The Library space is the track table and the inspector beside it: `Library.svelte`, `TrackTable.svelte` and `Inspector.svelte` in `ui/src/lib/library/`. [#52](https://github.com/BradHudsonGrant/RESONANCE/issues/52) builds them to this page. Sizes are at the reference window, 1586 by 992.

The table is the library. It starts right under the filter pills, with no playlist cards above it and no switch to a card view.

## Header

- The title "Library" in 27 px Space Grotesk 500, and the track count beside it in 13 px mono and Text 2.
- Beside the count, the Tag and Analyse buttons (`T` and `A`), 34 px high. They switch the table into a mode, below. The one in use shows pressed, and a second click goes back to the plain library.
- On the right, the mode's action, then a 34 px filter button with a sliders icon, and the Add music folder form while the library is empty.
- 16 px under the title, the quick filters bar (below). It starts with the mode's filter pills, 24 px apart. The active pill is inverted, the others are Text 2.

## Modes

The plain library is for finding and choosing tracks. Tag and Analyse mode change the tools for one job and leave the frame alone: the sidebar, the search box, the selection, the player, the inspector header and the user's own columns stay as they are. The rules for each mode live in `crates/core/src/library_mode.rs`, and the mode is kept with the table's columns in the library database.

| | Library | Tag | Analyse |
| --- | --- | --- | --- |
| Adds columns | None | Genre, Label, Year | Energy, Grid confidence |
| Pills after All tracks | Favourites, Recent | To review, Not looked up, No match, Done | Unanalysed, Needs a check, Analysed |
| Action | Add music folder | Look up tags (N), for the tracks in view not looked up yet | Analyse (N), for the tracks in view not analysed yet |
| Inspector opens on | Overview | Tags | Analysis |

- A mode's columns sit after the user's and are never dropped on a narrow table, which scrolls instead. A column the user already shows stays where they put it. Leaving the mode takes its columns away, and a sort on one of them with it. Picking a column in the chooser makes it the user's own in every mode.
- The pill in use stays when the new mode offers it and goes back to All tracks when it doesn't, so a filter never hides tracks with nothing on screen to say so.
- Tag mode's pills follow the look-up stages in `crates/core/src/prep.rs`. Analyse mode's Needs a check holds analysed tracks whose grid is under 75 % confidence and hasn't been checked, the same rule as Ready's Check the grid. Analysed holds every analysed track, checked or not.
- The action's count is of the tracks in view, so inside a playlist it works on the playlist. It is greyed out at 0.
- The inspector moves to the mode's tab when the mode changes. A tab picked after that stays as the selection moves.

### Tag mode

Tag mode is where tracks get their tags. It took over from the Prep space ([#245](https://github.com/BradHudsonGrant/RESONANCE/issues/245)), and the review of a track's matches is the inspector's Tags tab.

Each track sits in one look-up stage, and the pills are the stages in the order a user works through them:

| Pill | What it holds |
| --- | --- |
| To review | An online match's suggestions are waiting for a decision |
| Not looked up | No look-up has run for the track. Fixes from its own tags or name may be waiting |
| No match | A look-up ran and found nothing usable. Fixes from the file may be waiting |
| Done | The track was matched and its suggestions have all been saved or skipped |

The rule that gives a track its stage lives in `crates/core/src/prep.rs` (`PrepStage`), and the Ready status reads the same stage for Needs tags. Fixes read from a track's own tags and file name are worked out when Tag mode opens and when tracks arrive while it is open, so they show in the pills, and Save suggestions works them out for the tracks it saves.

**Look up tags (N)** in the header takes every track in view not looked up yet. Look up tags in the selection actions, the row menu or `F` takes the ticked tracks, or the selected one. While a look-up runs, a strip under the pills shows how many tracks are done, with Details for the activity sheet, and the rest of the app stays usable. When it ends, the strip says how many tracks it looked up, how many are ready to review and how many found nothing, and **Show them first** puts the table on To review.

A track the catalogues do not know, such as an edit sold only on Bandcamp, is looked up on the Bandcamp page its names point at: first the Bandcamp sellers that other tracks sharing its artist, remixer or mix name were matched to, then the remixer or the name in the mix, the artist, the label and the release named in the title, with the title as Bandcamp writes it in the address. An artist who sells under another name is found once one of their tracks is matched, by search or by a pasted link. Bandcamp's own search is not used: its rules for automated visitors exclude it.

A title that ends in the release it came from, such as `Track [Label Vol.4]`, is searched without it, and the release becomes the album hint. A track counts as looked up once a look-up has run, even if one provider failed. The next look-up tries it again.

With tracks ticked, the selection actions add **Save suggestions** (`Shift+A`), which saves every suggestion waiting on them.

Rows stay where the table's sort and pill put them. A track saved while To review is on leaves the pill, and the next one takes its place under the selection.

#### Keys

| Key | Action |
| --- | --- |
| `Enter` on a row | Save every suggestion, or look the track up when nothing waits. It opens the inspector on Tags |
| `S` | Skip the track's suggestions or fixes |
| `F` | Look up tags for the ticked tracks, or this one |
| `Shift+A` | Save every suggestion for the ticked tracks |
| `E` or `B` | Edit tags for the ticked tracks, or this one |
| `1` to `9` | Choose that match, only while the Tags tab has focus |

`Enter`, `S` and `F` also work with focus in the Tags tab. `Ctrl+Z` undoes the last save, as it does any change.

## Track table

A virtualised table: a 31 px header and 33 px rows, with 1 px lines between rows. Only the visible rows and a small margin are drawn, so 100,000 rows scroll within the 16 ms frame budget ([#40](https://github.com/BradHudsonGrant/RESONANCE/issues/40)). Column widths and drop rules live in `ui/src/lib/library/columns.ts`.

| Column   | Width                     | Drawn as                                                            | Drops                                    | Built in                  |
| -------- | ------------------------- | ------------------------------------------------------------------- | ---------------------------------------- | ------------------------- |
| Tick box | 30 px                     | 16 px box, 3 px corners, control border. The whole 30 px cell ticks, at the full row height                           | never                                    | #52                       |
| Artwork  | 44 px                     | The cover at 24 px with 4 px corners (`--thumb-row-radius`), Surface 2 where there is none. The whole cell plays | never                                    | M6 |
| Title    | `minmax(150px, 1.8fr)`    | 13 px sans 500, Text, cut with an ellipsis                          | never                                    | #52                       |
| Waveform | 140 px                    | `Waveform mode="inline"`, from the overview kept by audio hash      | in the chooser under Audio, off by default | #52, overviews in M5      |
| Artist   | `minmax(120px, 1.3fr)`    | 13 px sans, Text 2                                                  | never                                    | #52                       |
| BPM      | 58 px                     | 13 px mono, right aligned                                           | never                                    | #52, analysed in M5       |
| Key      | 52 px                     | 13 px mono, in the notation chosen in Settings                      | never                                    | #52, analysed in M5       |
| Time     | 56 px                     | 13 px mono, right aligned, Text 2                                   | never                                    | #52                       |
| Ready    | 112 px                    | What the track still needs, 13 px sans, Text 2, and Ready in Muted. The whole cell opens the fix | never                                    | M6 |
| Energy   | 54 px                     | `MeterBar`, the analysed energy as a level from 1 to 5. Added by Analyse mode, or picked in the chooser | as a picked column                       | #52, analysed in M5       |
| Grid confidence | 136 px             | 13 px mono, right aligned: how sure the analyser is of the grid in percent, or Checked once the user has checked it in the grid editor. Added by Analyse mode | as a picked column | #244 |
| Actions  | 56 px                     | 24 px favourite button and 24 px more button                        | never                                    | #52 for more, M2 for star |

The table is a container (`container-type: inline-size`), so it drops columns by its own width, whatever narrowed it: the window, the sidebar or the inspector. The default columns, Artwork, Title, Artist, BPM, Key, Time and Ready, stay at every size.

Artwork is where a row plays. Hovering it shows play, the row being heard shows sound lines, a paused one shows play, and a missing file shows the missing icon, which opens Relink. The icon sits on the cover under a 72 % wash of the background colour, so it reads on any picture. Covers are left out while the table scrolls faster than 4 px a millisecond and load 100 ms after it slows down. In a table without the Artwork column, the sound lines or the missing icon go in front of the title, and a double click or `Space` plays. A missing file's row reads in Muted, except its Ready value. The table has no row numbers: a track's position shows once playlists have one ([#247](https://github.com/BradHudsonGrant/RESONANCE/issues/247)).

### Ready

Ready is the only status a track has. The rule is in `crates/core/src/ready.rs`, and the first of these that applies shows:

| Status | When | A click opens |
| --- | --- | --- |
| Missing file | The file is not where it was | Relink |
| Quality problem | The quality check found damage, dropouts or fake lossless. Clipping doesn't count, because nearly half of a real library is mastered that loud and another copy is no different | Quality in the inspector |
| Needs tags | A look-up's suggestions are waiting, the artist or title is missing, or the track was never looked up and has no genre, label or year | Look up tags in the inspector |
| Needs analysis | Analysis hasn't been through the recording | Analysis in the inspector |
| Check the grid | The analysed grid has under 75 % confidence, or there is no grid | The grid editor |
| Duplicate | Another file in the library holds the same recording | Copies and versions in the inspector |
| Ready | Nothing is left to do | Nothing, the click selects the row |

A look-up that finds no label doesn't hold a track back for good. A grid that is already right is settled with Grid is right in the grid editor, and any edit to it settles it too.

The column sorts worst first. Its filter takes any of the statuses. Not ready, Missing file and Duplicate are starter quick filters, and `/not ready` and `/needs tags` work in the command bar. Tag mode's pills read the same look-up stage that Needs tags does. The status is kept per file in the database and worked out again when anything it depends on changes.

A BPM or key the user set carries a 10 px tick in Text 2 in the gutter to the left of the value, as `Provenance` draws a confirmed value; a value from the file is plain. The same tick marks them in the inspector, the tag review and the Mix deck headers. Where the file has no BPM or key, the column shows the analysed one in Text 2 with the 6 px hollow estimate mark in the same gutter, and sorts and filters on it. Hovering says it is analysed and not in the file yet.

A selected row sits on Raised inside a 1 px control border frame with 6 px corners. Its tick box is filled in Text with a dark tick, and the 2 px accent mark sits at its left. The accent goes nowhere else on the row.

The selected row is the one with focus, where the arrow keys move from. When several rows are ticked, the others sit on Surface 2 with a 2 px mark in the control border colour, so the focused row still reads apart from the ticked ones. The row being heard shows sound lines over its artwork. In forced colours the focused row's frame and mark are Highlight and a ticked row's mark is CanvasText.

The selected track stays selected through a sort, and through any search or filter that still finds it. The table then scrolls so its row sits in the middle of the view, with its new neighbours on both sides. The inspector and the preview carry on as they were, because the track is the same one. When the new rows don't have it, the selection clears and the table starts at the top, and so it does when another playlist opens. The core finds the track and sends the page it is on (`tracks_keeping`), so it is found wherever it has gone.

## Auto-preview

Auto-preview plays each track as the user moves through the table, so a crate can be heard by holding the down arrow. It is off by default. The Auto-preview button in the player bar or `P` turns it on and off, and the choice is kept in the library database, so it is the same after a restart. Turning it on plays the row the user is on.

With it on, a plain click on a row or a move with the arrow keys, Page Up, Page Down, Home or End swaps the preview to that row through the same 5 ms fade a seek uses. A row that is already playing carries on, and a paused one resumes. A row whose file is missing keeps the last track playing, so arrowing past one does not cut the sound. `Shift` and `Ctrl` clicks build a selection and do not change what plays. A double click plays the row and never pauses it. `Space` still pauses and plays.

Holding a key never queues loads: one is in flight at a time, and only the latest row waits behind it. There is no timer, so the first press is heard at once.

Settings has Previews, for where an auto-preview starts: the beginning, 30 % in, or a fixed time in seconds. 30 % in is the default, past most intros. A fixed time longer than the track plays it from the beginning. The rules live in `crates/core/src/preview.rs`.

## Columns

The table opens with Artwork, Title, Artist, BPM, Key, Time and Ready. A library kept from before still shows Energy until it is taken out in the chooser. Every other column is one step away and never shown until the user picks it. The rules live in `crates/core/src/columns.rs` and the choice is kept in the library database, so it is the same after a restart.

### Column chooser

A 24 px columns button sits in the header cell above the row actions, and right-clicking anywhere on the header opens the same menu under the pointer. It is a `role="menu"` popover on Surface with a 1 px control border:

- A search field at the top. Typing narrows the list by column name.
- The columns in five groups, each under a mono label: Track (Title, Artist, BPM, Key, Time, Energy, Grid confidence, Ready, Composer, Remixer, Mix, Comment), Release (Album, Genre, Label, Catalogue number, Year, Artwork), Audio (Format, Bitrate, Sample rate, Bit depth, Channels, Quality), File (File size, Date added, Date modified, Path, Folder) and Tags. Tags lists the tags the library holds that have no column of their own, as "Tag: Album artist", "Tag: Track number" and so on, and only the ones at least one track has.
- Each column is a `menuitemcheckbox`. Title is always ticked and cannot be cleared.
- Under the list, "Fit columns", then "Keep columns fitted" and "Wrap long text" as checkboxes, and "Reset to default", which puts back the default columns, their widths, library order, no wrap and no kept fit.

The menu takes focus on its first item, and `ArrowDown`, `ArrowUp`, `Home` and `End` move through it. `Escape` closes it and gives focus back to the button or the header that opened it. A ticked or cleared column changes the table at once and the menu stays open.

### Order and width

A header can be dragged left or right to move its column, and a 2 px line in Text shows where it will land. With a header focused, `Alt+Left` and `Alt+Right` move it one place.

Every column has a 9 px resize handle over its right edge, 4 px either side of its line and the full height of the header. It covers only the padding between two labels, so the sort buttons keep their clicks. It is a `separator` in the tab order with its width as its value. Dragging it, or `ArrowLeft` and `ArrowRight` while it has focus (8 px a step, 1 px with `Shift`), sets the width between 40 and 640 px. A double click, or `Enter` on the handle, fits the column to its widest value in view. Title and Artist share the room the other columns leave until the user gives them a width.

Fit columns, in the column menu and the menu of the empty table space, sizes every column in view to its widest value or its header, between 40 and 640 px, and gives Title and Artist what is left to share. Artwork and Waveform take their default widths. Keep columns fitted is off by default. With it on, the table does the same 100 ms after its width changes or a column comes or goes, and not while it scrolls, so columns hold still under the rows. A width set by hand turns it off. The choice is kept in the library database.

### Column states

- A header reads in Text 2. Hover and a sort turn it to Text.
- A sorted header shows an 11 px chevron. A secondary sort shows a smaller chevron and a mono "2" beside it, so the two read apart.
- A header being dragged sits on Raised with the control border. The rest keep their place until it lands.
- A resize handle shows a 1 px control border line on hover, on focus and while dragged. At rest it is invisible, so the header stays calm.
- Artwork is a 24 px thumbnail with 4 px corners, the same picture as the inspector. A track without one shows an empty Surface 2 square, so the rows keep one shape.

### Sort

A click on a header, or `Enter` on it, sorts by that column, then reverses it, then goes back to library order. `Shift` with either adds the column as the secondary sort, which orders the tracks that tie on the first, and cycles it the same way without touching the first. Empty values go last in both directions. Path and Folder both sort by folder and then by file, which is the library order. Artwork does not sort.

### Density and wrap

Wrap is off by default. Off, every row is 33 px, a value too long for its column ends in an ellipsis and its full text shows in a tooltip. On, a row grows to fit its longest value up to three lines, and anything longer is cut on the third line with an ellipsis. Rows that wrap are measured as they are drawn, so scrolling stays smooth and the scroll bar settles as the table is read.

### Narrow tables

When the columns don't fit at their widths, the columns the user picked go, the last picked first. The default columns and the mode's never go. When any have dropped, a "+N" mono button sits beside the columns button and opens the chooser, where each dropped column is marked "Hidden, too narrow". The columns come back in reverse order as the table widens. Nothing moves above the table, and the header keeps its height.

## Filters

Any column can narrow the table, with conditions that suit what it holds. The rules, the wording of every filter and the ranking of recommendations live in `crates/core/src/filter.rs`, so the bar, the drawer, the command bar and the menus all say the same thing.

| Column holds | Conditions |
| --- | --- |
| Text (Title, Artist, Album, Genre, Label, Catalogue number, Composer, Remixer, Mix, Comment, tags) | contains, is, is not, starts with, is any of, is none of |
| A number (BPM, Time, Year, Bitrate, Sample rate, Bit depth, Channels, File size, Grid confidence in percent) | between, under, over |
| A date (Date added, Date modified) | between, before, after |
| A choice (Key, Format, Quality, Ready) | is any of, is none of |
| Artwork | is missing, is present |
| Path, Folder | contains, starts with |

Every column that a track can lack also has "is missing" and "is present", so "No genre" and "No artwork" are one step. Quality's choices are its flags (Damaged, Clipping, Dropouts, Fake lossless), and its cell shows the most serious one. "Is not" and "is none of" keep tracks that have no value, so hiding a genre never hides untagged tracks. Conditions combine with AND. One level of "any of these" groups conditions with OR, for example "No genre or no label".

### Adding a filter

- The column chooser opened by right-clicking a header starts with "Filter by Genre…", which opens the drawer with a new Genre condition.
- Right-clicking a cell opens the row menu with the two filters its value suggests first, "Only tracks from this label" and "Hide this label", or "Only tracks without a label" when the cell is empty.
- The filter drawer lists the active conditions, each as a field, a condition and a value, and "Add a condition" and "Add an any-of group" under them. The drawer applies each condition as soon as it is complete.
- The command bar takes `/` filters: `/missing genre`, `/has artwork`, `/bitrate < 320`, `/bpm 125-132`, `/format flac`, `/year >= 2020`, `/label is Anjunadeep`, `/genre not techno`. The list under the field names the filter the text makes before Enter applies it.

Every filter added counts once in the library database, for recommendations. Nothing leaves the machine.

### Quick filters bar

The bar is the pills row. It keeps the pills' height and slot, does not wrap, and scrolls sideways when it is too long, so nothing above the table ever moves. From left to right:

- The pills.
- The active filters as removable 26 px tokens on Surface 2 with a 1 px control border: the filter's words in 12 px sans, the number of tracks it matches in mono Text 2, and a 24 px remove button separated by a 1 px hairline. Clicking a token opens its menu: Edit in the drawer, Pin to quick filters (or Unpin), Save as smart playlist, Remove. After the tokens, a Clear filters button when more than one filter is active.
- The pinned filters, then up to five recommended ones, as 26 px chips on Surface with a 1 px border and 12 px horizontal padding, spaced 10 px apart with no decorative dots or badges. A chip adds its filter, and its tooltip says whether it is pinned or recommended. A pinned or recommended filter that is active shows as a token and not as a chip.

Right-clicking a chip, or `Shift+F10` on it, opens its menu: Move left, Move right, Pin (on a recommended one) and Remove. `Alt+Left` and `Alt+Right` move a focused chip one place. Moving a recommended chip pins it. Removing a recommended one stops it coming back.

Recommendations are on by default and come from what the user filters by most, with recent use counting for more. A new library starts with Not ready, No genre, No artwork, Lossless and Under 320 kbps until real use replaces them. Missing file and Duplicate come after Not ready, each only while some track has that status. A chip that filters on Ready shows how many tracks in the library it holds, in mono after its words. Settings, under Library, has "Recommend quick filters" to turn them off.

The match counts follow the table: while one count is on the wire only the newest waits behind it, with no timer.

### Smart playlists

"Save as smart playlist" names the active filters, search and pill and adds them to the playlists in the sidebar. A smart playlist holds filters, never tracks, so new tracks that match show in it.

Opening one puts its search, pill and filters on the table. Its name is the title and its row is marked for as long as they stay as saved; a sort doesn't count. After a change the table is Library with those filters. Going to Library from an open smart playlist clears them, and so does opening another playlist.

## Playlists

An open playlist is the same table with a # column after the tick box: the track's place in the playlist, in 12 px mono, Text 2 and right aligned. It is 60 px wide and can't be moved, resized or hidden. It isn't in Library or in a smart playlist.

Library and playlists keep a sort each, so a playlist opens in its own order however Library is sorted. Clicking # puts that order back.

Tracks can be moved while the playlist is in its own order, with no search, pill or filter on:

- Drag a row. A 2 px line in Text shows where it will land, and the table scrolls while the pointer is within 32 px of its top or bottom.
- `Alt+Up` and `Alt+Down` move it one place. When the playlist is sorted or filtered, the activity line says to sort by # and clear the filters.
- The row menu has Move up, Move down, Move to top and Move to bottom.

Dragging a row onto a playlist in the sidebar adds the track to it. Add to playlist and `C` do the same. The playlist under the pointer gets a 1 px outline in Text. Playlists that follow a file, smart playlists and the open one don't take tracks.

Dragging a ticked row takes every ticked track. A label by the pointer has the title or the count, such as `3 tracks`. Escape stops the drag and nothing moves.

A playlist that follows an M3U file can't be changed here. Its order is the file's.

### Folders

Playlists sit in folders, and folders in folders, as deep as needed. A folder row has an arrow before its name and no count, and each level is indented 12 px. Clicking a folder opens or closes it. Folders start closed, and the library keeps which ones are open.

Playlists and folders are moved in three ways:

- Dragging one in the sidebar. The top or bottom half of a row puts it before or after that row, shown by a 2 px line in Text. The middle half of a folder puts it at the end of the folder, shown by a 1 px outline. Escape stops the drag.
- `Alt+Up` and `Alt+Down` on a focused row move it one place inside its folder.
- Move up, Move down and Move to folder in its menu. Move to folder lists every folder by its path, such as `2026 / Fabric`, and Top level.

A name has to be free only inside its folder. One moved into a folder that already has its name gets a number, such as `Warm up 2`. Deleting a folder keeps what it held: its playlists and folders take its place, one level up. A folder holds no tracks, so it can't be opened, exported or given tracks.

Every playlist edit can be undone: adding, removing and moving tracks, and making, renaming, moving, duplicating and deleting playlists and folders. None of them asks first. The activity line names the change with Undo, such as `Removed 1 track from Warm up`, and `Ctrl+Z` takes back the newest change, to files or playlists. A removed track goes back to its old place. An undo that no longer applies, because the playlist was deleted or changed since, says so and changes nothing ([ADR 0040](../adr/0040-playlist-edits-in-the-journal.md)). Stop following still asks, since it drops the link to the playlist file.

## Selection actions

Selection never moves the table. While any track is ticked, the selection actions take the place of the quick filters bar, in the same slot: the count ("3 selected"), Select all, Add to playlist, Look up tags, Save suggestions in Tag mode, Batch tags, Rename, Move to bin, Remove from the open playlist, and Clear. When the selection clears, the bar comes back. Nothing is inserted above the table, so the header and every row stay where they were and the pointer stays on the row it clicked. No bar, chip row or banner may appear above the table and push it down.

- The pills stay in the layout, hidden, so the slot keeps their height.
- Select all, `Ctrl+A` and the header box tick every track in the view, and a `Shift` range ticks every row between its ends, loaded or not. The core gives the IDs in the table's order (`track_ids`), and the actions wait until they arrive, so none runs on part of the choice.
- Ticks are kept by track, so they survive a sort, a search and a filter. When some are hidden the count says so: `3 selected, 2 not in this view`. The actions still take all of them. Opening another playlist clears them, and a track that leaves the library loses its tick once the whole library is in view.
- `Shift` clicks on rows select no text. The inspector's text can still be selected.
- Select all stays in place and turns disabled once every track is ticked. The count uses tabular figures and a fixed minimum width, so going from 9 to 10 does not move the buttons.
- Escape clears the selection unless a menu or sheet is open, and focus goes back to the table. The count is a polite live region.
- In forced colours the actions carry a 2 px Highlight mark at their left, so they read as different from the pills.

### Row menu

Right-clicking a row, its more button, the inspector's more button and `Shift+F10` on the selected row open one menu: Preview, Add to playlist, Look up tags, Analyse, Edit tags, Show in folder (desktop app only), Copy artist and title, Replace file, Rename file and Move to bin.

- When the row is ticked the menu acts on every ticked track and says how many, as in `Analyse 12 tracks`. On a row that isn't ticked it acts on that row, and selects it without starting a preview.
- A missing file offers Relink, and nothing that needs the file. With several tracks, the missing ones are left out of the counts for Look up tags, Analyse and Rename.
- Right-clicking below the last row offers Add music folder and Select all.

## Renaming files

Rename files, in the header beside Add music folder, opens the Rename sheet for the tracks the table shows: the open playlist, the filtered view, or the whole library. Rename in the selection actions opens it for the ticked tracks. The sheet names the scope and the file count first, then the template field, its tokens, and a preview of up to 50 files with problems first: old name, new name and a status (Ready, No change, Name taken, No artist, Folder path too long, File missing). A line under it counts ready, unchanged and blocked files. The primary button says what it will do ("Rename 1,240 files") and is off when nothing is ready. After a rename, or once a large batch has finished, the sheet offers Undo for the last rename.

Move to bin asks once before anything moves: the sheet names how many tracks, says their files go to the Recycle Bin or the Trash and that Undo can put them back. When the bin refuses a file nothing moves, and the sheet turns into Delete for good, which says it cannot be undone and uses the danger button. History lists every change to files and playlists between the active and recent jobs, newest first: the summary in 12 px Text, the date in 11 px mono and the state (Done, Undone, Put back, Failed, Running, Waiting) in 11 px, both Muted, and what recovery did after a crash in Text 2. Each change that can be undone has its own Undo button. Ctrl+Z in the Library undoes the newest change that can be undone, and the [activity line](shell.md#activity-line) says what it was, so what it did, or why it could not, shows in one place ([ADR 0027](../adr/0027-operation-steps-and-recovery.md)).

Replace file is on the inspector's File tab, and in the desktop app a file dropped on a row or the Inspector opens it with that file. The sheet takes a path, or Browse file in the desktop app, and FFmpeg presets that convert or repair the track's own file into a copy to compare. The comparison is a table of Current against New (format, bitrate, sample rate, bit depth, length, loudness, true peak, spectral cutoff, quality) with numbers in mono, then relation, fingerprint match, offset and speed ratio, and the verdict above it in 14 px Medium. A segmented control chooses Replace or Add as a separate track, starting from the verdict, and the note under it names the file the new copy becomes and how many cues move ([ADR 0028](../adr/0028-replace-alignment-and-ffmpeg.md)). Settings shows the FFmpeg it found, or how to install it.

Settings has the same template field under File names, previewing the first three tracks. It holds the template the sheet starts from. Nothing is renamed from Settings.

## Inspector

The column on the right, 420 px at the reference size, on Surface with a 1 px border on its left. It has no title bar: it opens straight into the track. A header stays at the top and the tab under it scrolls.

### Header

- 72 px artwork with 8 px corners, the title in 20 px Space Grotesk 600 over 2 lines at most, the artist in 14 px Text 2 on one line, then BPM, key and time in 13 px mono. A BPM or key the user set carries the confirmed tick, and a value the track doesn't have takes no room.
- Under them the Ready status, a button that opens the fix until the track is ready. On the right are preview, star, more and hide.
- The artwork is the user's picture, else the file's front cover, and a track with neither shows a still frame of the dot wave seeded from the track. The artwork is a button: it opens a picker for a JPEG or PNG, and takes one dropped on it, with a dashed control border while a file is over it. A picked picture goes into the file at once, or after the changes are shown when Settings says to ask ([ADR 0037](../adr/0037-save-writes-the-file.md)). An error from a picked picture shows under the header.

### Tabs

Overview, Tags, Analysis and File, in `SegmentedTabs` as wide as the header. The tab stays as the selection moves, and clicking a status that isn't ready switches to the tab that fixes it. Parts are split by inset 1 px dividers, with mono labels over 13 px values.

Overview:

- Genre, Label, Release and Year.
- The energy curve (`Waveform mode="curve"` with five time labels), then five `TraitBar` rows (Danceability, Energy, Warmth, Vocal presence, Groove), once the track is analysed.
- Playlists: removable 26 px tags and a round add button.
- Transition suggestions: three rows, each with a small play button, title and artist, a mono line saying why it fits, a score badge and a more button, and a "View all" link in the header. Matches arrive in M6 and transition scoring in M10.

Tags:

The tag review, in this order ([#246](https://github.com/BradHudsonGrant/RESONANCE/issues/246) reorders it and makes every tag editable in place):

- The verdict: the match's confidence in mono and the evidence in plain words, such as whether the audio fingerprint matches, how the length compares and which providers agree. A match on names alone says to listen before saving. A track not looked up says so, with **Look up tags**; one with no match has **Look up again**. When providers were skipped for want of a key, **Provider settings** opens their section.
- **Matches found**: every release the look-up found, numbered, each with its cover and confidence. The one in use says In use and the others Use. Choosing another, or pressing its number, updates the suggestions.
- **Tags**: every tag a file can hold, the file's value beside the suggested one, with Missing where the file has none. Each suggestion has its own **Save**, and **Save all** takes every one. The mix is part of the title, as stores and DJ software write it. A suggestion that differs from the file only in letter case is not offered, and a value the user typed is never offered over and is marked Yours. Below 520 px of tab width the tags take one value column: the suggestion, or what the file holds when nothing is suggested.
- **Cover**: the file's cover and each match's cover at a size worth judging. Choosing a match's cover suggests it; choosing the file's keeps it. Match covers are fetched for viewing when the track opens and are not suggested until chosen.
- **Use a release link** takes the address of a release page and looks the track up from it. **Find on Bandcamp** and **Find on SoundCloud** open the store's search for the track, in its own window in the desktop app; when that window shows a release, **Use this page** appears under the link box. In a browser the search opens in a new tab. A release link pasted anywhere outside a text box while the tab is open, or dropped on it, is looked up for the track ([ADR 0035](../adr/0035-finding-store-pages.md)).
- **Search details** shows what each provider returned, and links to provider settings when a key is missing.
- The actions: **Save N changes** writes every suggestion, so the track leaves To review, and **Skip** sets every suggestion aside. **Edit tags** and **Rename file** act on the ticked tracks, or this one when none are ticked.

While an action runs the buttons wait, and the [activity line](shell.md#activity-line) says what was saved, with Undo, or why nothing was. A file that has changed or cannot be written is named there with the reason, and its suggestions stay waiting. With **Write changes into files** on Ask each time in Settings, every save first lists the files and what would change in each. Cancel saves nothing.

Edit tags on several tracks opens on the value box. An empty box changes nothing, and the sheet says to type a value or tick **Clear this field**. Clearing is its own choice, and the button names it: `Clear genre on 3 tracks`. The count is of tracks whose value will change. Apply writes the files, and Undo takes the whole edit back.

A missing file's Tags tab says so, with Relink.

Analysis, with only the parts analysis has produced. A track whose file is missing says so at the top, with Relink, in place of the grid editor. When the file goes while the editor is open, the editor says it and has Relink under the lane.

- A summary line with the key through `Provenance` and a tuning hint such as `+15 cents` when the recording sits 10 cents or more from A4 = 440 Hz. An unanalysed track says Not analysed yet beside an Analyse button that queues it. A track a job will reach says Waiting to be analysed instead, and selecting it puts it next in that job, and one a job is on says Analysing and the stage, such as `Analysing · Finding beats`; each result fills in as its stage finishes.
- Beat grid: a mono Beat grid label with the tempo to two decimals and its provenance, then the track's waveform zoomed to 6 s around the playhead, with the grid drawn over it ([ADR 0034](../adr/0034-beat-grid-editor.md)). Dragging the lane scrolls it, or seeks while the track previews; dragging a warp marker's handle moves it. Below are nudge (5 ms, or 1 ms with Shift), 0.5x, 2x, Set downbeat, Tap, Metronome and Warp marker, then Grid is right, which keeps an analysed grid as the user's own, or Use analysed grid once the user has one. With focus in the editor, Left and Right nudge, B sets the downbeat, minus halves, equals doubles, T taps, M toggles the metronome and W pins a warp marker; those keys stay in the editor. A track with no grid says to play it and tap along.
- The phrase strip (`PhraseStrip`, labels such as `Intro 16`) laid over the track's length, the proposed cues with Save and Dismiss (clicking a cue's name plays from it, and a saved cue moves to the user's cues), and at most 3 notes, such as "Beatless intro" or "Ends cold, loop offered at bar 105". "Low grid confidence, check the grid" comes first and sits in Text 500; the rest are Text 2. A Details button, closed by default and remembered, opens confidences, tuning and crest factors. The note rules, labels and thresholds live in `crates/core/src/analysis_display.rs`.
- Loudness, Range and True peak, such as `-9.8 LUFS`, once the file has been checked.

File:

- Format, such as `WAV · 44.1 kHz · 24-bit`, Size and Location. A missing file says so here, with Relink.
- Quality: once the file has been checked. A mono Quality label, then each flag: its name in 13 px Text 500, Confirmed or Likely in 11 px Text 2 beside it, and the reason in 11 px Text 2 on the next line. A file with no flags says "No problems found" in Muted ([ADR 0025](../adr/0025-quality-checks-in-the-identity-decode.md)).
- Copies and versions: only when the track has either. Copies lists every file of the same recording, the track's own first: how it relates (This file, Same file, Same audio, or Another encode with its match percentage) in 13 px Text, Best copy beside the one worth keeping, the format and length in 11 px mono Text 2, and the whole path in 11 px Muted, wrapped, because copies in one folder differ only at its end. Versions lists one file for each other cut of the song with its title and Different mix or Different length. Each present copy has Keep this one. It asks once, naming how many others go to the bin, and Move the others to bin does it. The activity line says what moved, with Undo, and the selection goes to the track the kept file belongs to. Versions never get a button ([ADR 0026](../adr/0026-copies-and-versions.md)).
- Replace file.

Below 1280 px wide the inspector is a sheet, closed until a track is selected or I is pressed ([ux.md](ux.md#window-sizes)).

## Left out from the board

`concept-dark.png` shows three things the library doesn't have:

- The Table and Card view switch. The library is always a table.
- The Tension column, and the Tension tab beside Energy in the inspector. Tension is not a planned analysis output.
- The four collection cards and the New collection card above the table. They move to Sets (M10), and in Library playlists are listed in the sidebar.

[ADR 0012](../adr/0012-concept-boards-as-design-target.md) records why.

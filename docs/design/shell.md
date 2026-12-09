# Shell

The shell is the frame around every space: the top bar, the sidebar, the command bar and the player bar. It lives in `ui/src/App.svelte` and `ui/src/lib/shell/`, and [#51](https://github.com/BradHudsonGrant/RESONANCE/issues/51) builds it. Sizes below are at the reference window, 1586 by 992. How each region changes with the window is in [ux.md](ux.md#window-sizes). Where a part needs data the app doesn't have yet, the milestone that brings the data is named next to it.

## Top bar

50 px tall, full width, on Surface with a 1 px border under it.

- Left, 20 px from the edge: the mark (19 by 21) and the RESONANCE wordmark (16 px), 18 px apart.
- Middle: the [activity line](#activity-line).
- Right, 20 px from the edge: two 28 px icon buttons with 18 px icons in Text 2, 30 px apart centre to centre.
  - Audio status. Opens the audio device and latency popover. Live in M7.
  - Settings. Opens settings as a sheet. #51 gives it the theme switch (Dark, Light, System). Music folders arrive in M2, provider keys and the key notation (Camelot, Open Key, Musical; #126) in M3, the field analysed energy is proposed for (Off, Comment, Composer; #209) in M5, and audio and MIDI devices in M7.

Settings sits here, as `concept-dark.png` shows, and not at the foot of the sidebar ([ADR 0012](../adr/0012-concept-boards-as-design-target.md)).

### Activity line

One line of 12 px text in Text 2, centred between the wordmark and the tools, cut with an ellipsis when it doesn't fit. It shows the first of these that there is:

1. How the last action ended, such as `Renamed 3 files`, for 6 seconds, or for as long as the pointer or the keyboard is on the line. A change to files has Undo beside it.
2. An error, with an icon and a dismiss button. It stays until it is dismissed.
3. The running job in words with its progress, such as `Analysing 12 of 340 · Night Drive · Finding beats`, and `+1` for each other job. Counts are tracks or files, each counted once. Pause (Resume once paused) and Cancel show on hover and whenever the keyboard is on the line, and keep their place when hidden.
4. Nothing. The place still opens the history: it says History on hover and on focus, and Open history is a command in the search box.

- The words for jobs come from `crates/core/src/jobs.rs`, and the words for a change to files from its operation. The snapshot carries both, and the core tells the page when either changes. The line says nothing about what ended before the app opened, or about a folder check that went well, because those also run each time a file changes.
- `Ctrl+Z` undoes the newest change to files or playlists and the line says what was undone, or why it couldn't be. Pressed again during an undo, it waits its turn.
- The result and the name of the running job are a polite live region, without the counts, which change many times a second. An error is an alert.

Clicking the line opens History, a sheet with the running jobs, the changes to files and playlists with their undo, and the finished jobs. It closes on a click outside. A paused job stops at its next file or batch, keeps its progress and stays paused after a restart. An analysis job names the stage its current track has reached (Decoding, Finding beats, Reading the key, Measuring bars, Finding phrases), and its bar moves as each stage finishes, so a 1-track job does not sit at 0 / 1. The stage order and weights live in `crates/core/src/analysis_stage.rs`.

## Sidebar

256 px wide on Surface, with a 1 px border on its right. From the top:

- The two-line mono label MUSIC INTELLIGENCE / FOR DJS (11 px, Text 2, 15 px line height) and a quiet collapse button (`[`).
- The spaces that work ([ux.md](ux.md#structure)) as 232 by 38 buttons with 8 px corners, a 16 px icon and a 14 px label. The active space sits on Raised with a 1 px border and the 2 px accent mark at its left. Library shows the track count in 12 px mono. Inactive spaces are clear, in Text 2, and turn Text on hover.
- Under Library, the playlists: a Playlists row whose add button opens a menu with New playlist and Import M3U, then one 27 px row per playlist with its count in 12 px mono and Muted. A smart playlist has a 13 px filter icon in Muted where the count would be. Tooltips say when a playlist is smart or follows an M3U file. An Update playlists button with a count shows while moved files wait to be written into M3U files.
- A playlist's menu, from its more button or a right click, has Open, Rename, Duplicate, Export as M3U and Delete. A smart playlist has no Export. One that follows a file has Read again in place of Rename, and Stop following in place of Delete. Its duplicate is an ordinary playlist with the same tracks.
- An Active set block under the spaces: a divider, the ACTIVE SET label and the current set with a 6 px status dot in Text 2. It arrives with sets in M10.
- The dot wave at the foot, full width and 78 px tall, fading upward into the surface.

Collapsed, the sidebar is 52 px wide and shows only the five space icons as 38 px buttons, each with a tooltip. The label, playlists, active set and wave are hidden.

## Command bar

At the top of the workspace, closed by a 1 px border under it.

- The search box: 42 px tall, 12 px below the top bar, on Surface with a 1 px control border and 10 px corners. A 16 px search icon, the 14 px placeholder `Search tracks, or type / for filters and commands`, and a Ctrl K badge on the right (⌘ K on macOS). Natural-language search is [#228](https://github.com/BradHudsonGrant/RESONANCE/issues/228).
- The panel opens over the table while the box has focus, so nothing under it moves. With no text it has a row of slash chips, then the commands. Clicking a chip puts its filter in the box with the value selected. The chips are for the mouse: typing `/` lists the same filters, then the commands, for the keyboard.
- The core picks the slash filters and puts the columns filtered by most first, with recent use counting for more. Ones never used keep a fixed order.
- Text searches as it is typed. From 3 letters, a command with a word that starts with the text is offered above the results, and Enter runs it. After `/` any length works.
- Analyse and Look up tags act on the ticked tracks, or the selected one, as they were when the box took focus. The panel names the track or the count. With none it says to select a track first, and Enter goes to the results.
- In a playlist the text searches that playlist. Search everywhere shows beside the box once there is text, and searches the whole library for it.

## Player bar

A card, not a strip: 60 px tall, 12 px corners, on Surface with a 1 px border, inset 20 px at the sides and 17 px at the bottom. From left to right:

- A 44 px round play button on Surface 2 with a control border, and a 28 px pause button.
- While a track is loaded, its 36 px artwork `Thumb` before the title and artist.
- Elapsed and total time in 12 px mono, the elapsed part in Text and the total in Text 2.
- The scrub bar, which takes the free width.
- The Auto-preview toggle, an icon button that shows as active while it is on, then the preview's mute button and volume slider ([library.md](library.md#auto-preview)).

Deck volumes, crossfader curve, EQ and headphone cue belong to Mix and arrive there with the decks in M7.

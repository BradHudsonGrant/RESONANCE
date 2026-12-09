# Structure, layout and interaction

The two concept boards are the design target, with `concept-dark.png` leading ([ADR 0012](../adr/0012-concept-boards-as-design-target.md)). This page says where each job lives, how the window is laid out at every size and how the app behaves. The look is in [visual-language.md](visual-language.md), the components in [components.md](components.md), and each region in [shell.md](shell.md), [library.md](library.md) and [mix.md](mix.md).

## Structure

The v0.7.0 overhaul replaces this section and the layout below with [journey.md](journey.md) ([ADR 0036](../adr/0036-one-library-with-modes.md)). Each part changes here as its issue lands.

The sidebar shows the spaces that work: Library today. Prep became Library's Tag mode ([#245](https://github.com/BradHudsonGrant/RESONANCE/issues/245)). Mix, Replay and Sets join it when their milestones build them. The activity line is in the middle of the top bar and Settings at its right.

Each space is a job with a beginning and an end. Analysis, history and "intelligence" are properties of tracks and sessions, so they are shown where the track or session is shown and have no page of their own.

| Space | Key | What it is for | Built in |
| --- | --- | --- | --- |
| Library | 1 | Every track, search and filters, with playlists listed under it in the sidebar | #51 and #52 for the shell and table, M2 for sources, search, playlists and preview |
| Sets | 3 | Building and generating sets | M10 |
| Mix | 4 | The decks, the coach and recording | #52 restyles the spike, then M7, M8 and M12 |
| Replay | 5 | Recorded mixes, their scores and progress over time | M9 |

Until its milestone, a space is not in the sidebar, its key does nothing and the command bar has no command for it. Development builds also have Mix on `4`, so the spike can still be opened and measured.

| Job | Where it lives |
| --- | --- |
| Add folders, choose subfolders | Settings > Music folders, and the Library sidebar |
| Browse, search, filter, playlists   | Library |
| New tracks, identify, fix tags, quality flags, duplicates, missing files | Library in Tag mode, the inspector's Tags and File tabs, and the Ready filters |
| Track details, grid and cue editing, replace | Inspector, expandable to a full track view |
| Similar tracks, what mixes next | Inspector > Transition suggestions, and the Next panel in Mix |
| Build and generate sets | Sets |
| Decks, coach, recording | Mix |
| Recorded mixes, scores, progress | Replay |
| Background work and undo history | The activity line and History |
| Organise folders | Library > Organise (a tool that opens a plan) |
| Other DJ libraries, controllers, models, audio device | Settings |

Always present: the command bar (Ctrl+K: search, commands, natural language), the inspector on the right (I toggles it), the player bar at the bottom, and the activity line in the top bar. History and Settings open as sheets over the current space.

Selecting one track fills the inspector. Selecting many shows batch actions.

## Layout

```
+--------------------------------------------------------------------------+
| mark  RESONANCE          activity line                    audio  Settings |
+-------------+----------------------------------------+-------------------+
| sidebar     | command bar                            | inspector         |
|             +----------------------------------------+                   |
| Library     |                                        | artwork, title    |
|  playlists  |  workspace                             | details, tags     |
|             |  table / set timeline / decks / replay | audio traits      |
| Sets        |                                        | energy            |
| Mix         |                                        | suggestions       |
| Replay      |                                        |                   |
| dot wave    |                                        |                   |
+-------------+----------------------------------------+-------------------+
|  player bar                                                              |
+--------------------------------------------------------------------------+
```

At the reference size the top bar is 50 px, the sidebar 256 px and the inspector 420 px, and the player bar is a 60 px card inset 20 px at the sides and 17 px at the bottom. The tokens are in [visual-language.md](visual-language.md#sizes).

## Window sizes

The reference is `concept-dark.png`: 1586 by 992 CSS pixels at a device pixel ratio of 1. The full layout is designed from 1280 by 720 up to 5120 by 2160, at ratios 1, 1.25, 1.5 and 2. A 1920 by 1080 laptop at 150 % scaling gives exactly 1280 by 720. Below that, two waveforms, a table with title, artist, BPM, key and time, and the transport can't all fit without clipping. The desktop window can still be made as small as 760 by 480 (`app/src/main.rs`), and the narrow rules below cover it.

At every size:

- Text never scales with the window. Font sizes stay at their tokens.
- Table rows stay 33 px. A taller window shows more rows.
- Layout works in CSS pixels, and a hairline stays 1 CSS pixel at every ratio.
- A canvas sizes its drawing buffer to its CSS size times `devicePixelRatio`, rounded, and puts waveform bars on whole device pixels so they don't shimmer at 1.25 or 1.5.

The layout responds with CSS media queries and container queries. Script only holds the user's own choices: `[` for the sidebar, I for the inspector, and the inspector's width.

| Region | Rule |
| --- | --- |
| Sidebar | 256 px. Below 1360 px wide it collapses to a 52 px icon rail. `[` collapses or expands it at any width. It never grows past 256 px. |
| Inspector | `clamp(340px, 26.5vw, 440px)`: 340 px at 1280 wide, 420 at 1586, 440 from 1660. Dragging its left edge sets any width from 340 px to 720 px or half the window, whichever is smaller, and always leaves the workspace 520 px. The edge is a `separator` in the tab order: Left and Right move it by 8 px, or 1 px with Shift. A double click or Enter puts back the width above. The width is kept in the library database, and the table drops and brings back columns as it changes. Below 1280 px wide it becomes a sheet over the workspace, closed until a track is selected or I is pressed. |
| Command bar | A 42 px search box as wide as the workspace, up to 1120 px. Its panel is up to 60% of the window high and scrolls. Slash chips that don't fit in its first row are left out. |
| Workspace | Takes every pixel the other regions leave, so it is the part that grows on large screens. The table drops columns with container queries ([library.md](library.md#track-table)) and stops growing at 2400 px. |
| Player bar | The scrub bar takes the free width. Below 960 px the volume slider shrinks from 86 to 64 px. |

What that gives at common sizes:

| Window | Sidebar | Inspector |
| --- | --- | --- |
| 1100 by 700 | 52 | sheet, closed |
| 1280 by 720 | 52 | 340 |
| 1400 by 900 | 256 | 371 |
| 1586 by 992 | 256 | 420 |
| 1920 by 1080 | 256 | 440 |
| 2560 by 1440 and wider | 256 | 440 |

## Keyboard

Everything is reachable from the keyboard. `?` outside a text field opens Keyboard shortcuts, a sheet that lists every one under Everywhere, Library, Tag mode, Beat grid and Mix, with a search over what they do and their keys. Mix shows only where the Mix space does. Tooltips show the shortcut of the control they describe.

The list is `ui/src/lib/shell/shortcuts.ts`. The key handlers, the tooltips and the sheet all read it, and a test fails when a handler reads a key that isn't in it. A shortcut answers to its exact modifiers, and `Ctrl` is also Command on a Mac. The main ones:

| Key | Does |
| --- | --- |
| Ctrl+K, or / outside a text field | Focus the command bar |
| 1, or Ctrl+1 | Library. The other spaces' keys work once they are built |
| ? | Show every shortcut |
| `[` | Collapse or expand the sidebar |
| I | Show or hide the inspector |
| Space | Play or pause the preview in Library, or the focused deck in Mix |
| P | Turn auto-preview on or off in Library |
| Down or Enter in the search box | Go to the tracks it found, when no suggestion is open. A selected track stays selected, otherwise the first one is. |
| Escape in the search box | Close the suggestions, then clear the text |
| Up, Down, Page Up, Page Down, Home, End | Move through the table |
| Shift with Up or Down | Extend the selection |
| X | Tick or untick the row |
| Enter | Show the row in the inspector |

Opening a space puts focus on its main list, at the track that was open last. Coming back to Library from a search that still has text puts focus back in the search box.

Focus shows as a 2 px outline in the control border colour, and in the system text colour under Windows high contrast. Active decks and drop targets also get focus brackets.

## Interaction rules

- No chains of modals. Anything that changes files uses one confirm sheet that shows the diff.
- Ctrl+Z works for every journaled operation. The activity line says what was undone, and History lists past operations with an undo on each.
- Background work never blocks. A track a job needs the user for shows in a Ready filter or a Tag mode pill.
- Every view has designed empty, loading and error states. An error says what happened and what to do next.
- Dense by default: 33 px rows and tabular numerals. Don't swap tables for decorative cards.
- Honour the OS settings for reduced motion, more contrast and Windows high contrast.

## Showing where a value came from

- Measured: plain.
- Estimated by an algorithm or model: the value with a small hollow dot. Hover shows the source, version and confidence.
- Confirmed by the user: a small tick.
- Low confidence: a muted value, and the track's Ready status asks for a check.

One component does this, `Provenance.svelte`. Every data field uses it.

## Names

Use plain words: Library, Tag mode, Sets, Mix, Replay, History, Settings, Playlists, Coach, Replace, Organise, Look up tags. [journey.md](journey.md#names) has one name for each action.

Tag mode replaces the brief's Inbox, by way of Prep, and Replay replaces its Review ([#49](https://github.com/BradHudsonGrant/RESONANCE/issues/49)). The boards' own navigation names, such as Discover, Transitions, Set Builder, Practice, Listen and Explore, are not used.

Inbox and Review are retired as names. So are the names from the old chats: Job Orchestrator, Disk Steward, Sonic Constellations, Anchor, Catalyst, Intelligence.

Interface text uses British spelling, as v3 did. Code uses whatever the language ecosystem expects.

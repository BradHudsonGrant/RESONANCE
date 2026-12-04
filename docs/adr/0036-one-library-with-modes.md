# 0036: One Library with modes, and playlists for every list

Date: 4 December 2026. Status: accepted ([#232](https://github.com/BradHudsonGrant/RESONANCE/issues/232)). Replaces the five spaces and the collections in [ADR 0012](0012-concept-boards-as-design-target.md) and [ux.md](../design/ux.md#structure). The look in ADR 0012 still stands.

## Context

Six milestones in, the app works but is hard to follow. Using it on a real library showed:

- Library and Prep list the same tracks two ways. Prep shows covers and Library doesn't, and getting one crate ready means moving between them.
- Collections, smart views, favourites, M3U playlists and the planned sets are five kinds of list for one idea.
- Scan folder, Identify, Find a match and Analyse sound alike but do different things, and the order they must run in is left to the user.
- Activity and Settings are sheets that need a Done button, and a click that starts work shows nothing until Activity is opened.
- The A to B dock sits under the library, where it does nothing.
- The inspector is one long column in an order that doesn't follow the work, and the controls that find a release are split between its top and bottom.
- Right-clicking often opens the system menu.

## Decision

The app has three spaces: Library, Mix and Replay.

- **Library** is one table. Its plain view is the default, and two buttons switch it into Tag mode or Analyse mode. A mode adds a few columns, its own pills, a primary action and the inspector tab that opens. It never changes the sidebar, the search, the selection, the player, the inspector header or the user's own columns. Prep becomes Tag mode.
- **Ready** is the only status a track has. It says in words what the track still needs, and the modes filter on it.
- **Playlists** are the only kind of list, in folders. A smart playlist holds filters instead of tracks. Collections and smart views become playlists. A set (M10) is a playlist shown on a timeline, not a list of its own. The favourite star becomes a rating and a colour, which rekordbox, Serato and Engine DJ also keep.
- **Mix** holds the decks with the same table under them, so a playlist is one click from the decks. The A to B dock lives only there. Library gets a blend preview from the row menu once the M7 engine has two decks.
- The **inspector** has a fixed track header and four tabs: Overview, Tags, Analysis and File. It can be dragged wider or narrower.
- **Activity** becomes a line in the top bar that shows the running work and the result of the last action. The history opens from it on demand.
- **Settings** is a page with sections and a search, not a sheet.
- Sheets and popovers close on a click outside or on Escape. The app draws its own context menu everywhere except in text fields.
- Save writes into the file. There is no second kind of saved waiting to be written.
- Each thing has one name ([journey.md](../design/journey.md#names)). Identify runs on its own after a folder is added and has no button.

[journey.md](../design/journey.md) is the design for all of it. The issues are listed under v0.7.0 in the [roadmap](../roadmap.md).

## Consequences

- The overhaul comes first in v0.7.0. Discovery is built into the new layout, not the old one: matches show in the Overview tab, smart collections become smart playlists ([#227](https://github.com/BradHudsonGrant/RESONANCE/issues/227)), and the Analyse actions ([#229](https://github.com/BradHudsonGrant/RESONANCE/issues/229)) sit in Analyse mode.
- Keys `1` to `5` for the spaces become `1` to `3`. Prep's `1` to `9` for choosing a match work only while the Tags tab has focus.
- `docs/design/prep.md` is folded into `library.md` when Tag mode lands. `shell.md`, `ux.md`, `library.md` and `mix.md` are updated by the issue that changes each part, so the docs always describe what is built.
- Existing collections, smart views and starred tracks are migrated, not dropped.
- Spaces that aren't built yet are hidden rather than shown disabled.
- The overhaul is measured with a timed task script run before and after it.
- M10 builds the set timeline and generation on playlists.

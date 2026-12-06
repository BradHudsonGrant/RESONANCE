# Roadmap

One minor version per milestone. A box is ticked when the work is merged, with the evidence next to it.

A milestone is finished when every box is ticked with evidence, `just verify` passes, the budgets in [architecture.md](architecture.md#performance-budgets) have been measured again, the work is merged and the release is published. Work stops at the end of each milestone for a report.

The build order is library, then analysis, then mixing, then coaching.

## M0 Foundations, v0.1.0

[Milestone on GitHub](https://github.com/BradHudsonGrant/RESONANCE/milestone/1)

Repo and pipeline:

- [x] Private GitHub repo with squash merge only, branches deleted on merge, wiki off. Evidence: settings read back with `gh repo view` on 12 November 2026.
- [x] Local hooks: `commit-msg` rejects co-author trailers and generator footers, `pre-push` blocks direct pushes to `master`. Evidence: both tested by hand on 12 November 2026, each rejecting a bad input and passing a good one.
- [x] Labels, milestones and the M0 issues. Evidence: 28 labels, 13 milestones, issues [#1](https://github.com/BradHudsonGrant/RESONANCE/issues/1) to [#23](https://github.com/BradHudsonGrant/RESONANCE/issues/23).
- [x] Cargo workspace with the `core` and `cli` crates ([#6](https://github.com/BradHudsonGrant/RESONANCE/issues/6)). Evidence: merged in [#29](https://github.com/BradHudsonGrant/RESONANCE/pull/29); 11 tests pass.
- [x] One verify command, `just verify` ([#7](https://github.com/BradHudsonGrant/RESONANCE/issues/7)). Evidence: merged in [#30](https://github.com/BradHudsonGrant/RESONANCE/pull/30); `just verify` exits 0 on a clean branch and 1 on a commit message with a co-author trailer.
- [x] CI on pull requests ([#8](https://github.com/BradHudsonGrant/RESONANCE/issues/8)). Evidence: merged in [#32](https://github.com/BradHudsonGrant/RESONANCE/pull/32); the PR's own check passed, and `just verify` exits 1 on a badly formatted tree.
- [x] Issue and pull-request templates ([#9](https://github.com/BradHudsonGrant/RESONANCE/issues/9)). Evidence: merged in [#31](https://github.com/BradHudsonGrant/RESONANCE/pull/31); GitHub lists the three issue templates and the PR template.
- [x] Version script, changelog and release workflow ([#10](https://github.com/BradHudsonGrant/RESONANCE/issues/10)). Evidence: merged in [#41](https://github.com/BradHudsonGrant/RESONANCE/pull/41); the `v0.1.0-rc.1` tag drafted an unpublished pre-release with the 3.35 MiB installer attached and the changelog as its notes.

Development loop:

- [x] Typed command layer and `resonance serve` ([#11](https://github.com/BradHudsonGrant/RESONANCE/issues/11)). Evidence: merged in [#33](https://github.com/BradHudsonGrant/RESONANCE/pull/33) and [#34](https://github.com/BradHudsonGrant/RESONANCE/pull/34); the page in a browser shows the core's version through the generated client, and a connection without the token gets a 401.
- [x] `just ui` and `just serve`, with build times recorded ([#12](https://github.com/BradHudsonGrant/RESONANCE/issues/12)). Evidence: merged in [#35](https://github.com/BradHudsonGrant/RESONANCE/pull/35); `just serve` restarted the core after a change in `api` and kept the old one running through a build that failed, and the times are in [benchmarks/build-times.md](benchmarks/build-times.md).
- [x] Test fixtures: generated audio, and a local set of real tracks ([#18](https://github.com/BradHudsonGrant/RESONANCE/issues/18)). Evidence: merged in [#36](https://github.com/BradHudsonGrant/RESONANCE/pull/36); generated WAV and AIFF files decode through Symphonia to the samples that were written, and `fixtures-local/` holds 50 tracks (20 MP3, 10 FLAC, 8 AIFF, 7 WAV, 5 M4A, 1.45 GB) with a manifest, copied on 13 November 2026.

The spike:

- [x] Mix view: two decks playing real files, scrolling waveforms locked to the audio clock, meters over the binary channel, measured ([#13](https://github.com/BradHudsonGrant/RESONANCE/issues/13)). Evidence: merged in [#48](https://github.com/BradHudsonGrant/RESONANCE/pull/48); two decks played fixture tracks for about 14 minutes with no underruns, and the view held a 6.4 ms refresh with no missed frames up to a 2335 by 1128 canvas ([benchmarks/mix-view.md](benchmarks/mix-view.md)). Full-window swap-chain cadence is settled in [#71](https://github.com/BradHudsonGrant/RESONANCE/pull/71) ([#46](https://github.com/BradHudsonGrant/RESONANCE/issues/46)), and the 256-sample buffer is settled in [#105](https://github.com/BradHudsonGrant/RESONANCE/pull/105) and [#140](https://github.com/BradHudsonGrant/RESONANCE/pull/140) ([#47](https://github.com/BradHudsonGrant/RESONANCE/issues/47)).

Design and shell:

- [x] Design tokens, both themes, the primitives ([#14](https://github.com/BradHudsonGrant/RESONANCE/issues/14)). Evidence: merged in [#38](https://github.com/BradHudsonGrant/RESONANCE/pull/38); `/design.html` shows every primitive in both themes with the three fonts loaded from the dev server and no request leaving it, and [design/contrast.md](design/contrast.md) has the table, which a test rebuilds from the tokens.
- [x] Scan a folder into the database ([#15](https://github.com/BradHudsonGrant/RESONANCE/issues/15)). Evidence: merged in [#37](https://github.com/BradHudsonGrant/RESONANCE/pull/37); `resonance scan fixtures-local` added 50 tracks with none unreadable, a second run reported 50 unchanged, and a test compares every byte and modified time before and after.
- [x] App shell showing real data from a scan of the fixture folder ([#16](https://github.com/BradHudsonGrant/RESONANCE/issues/16)). Evidence: merged in [#39](https://github.com/BradHudsonGrant/RESONANCE/pull/39); the browser page and the installed app each showed the 50 fixture tracks, and the scroll measurements at 100,000 rows are in [benchmarks/library-table.md](benchmarks/library-table.md), settled in [#70](https://github.com/BradHudsonGrant/RESONANCE/pull/70) ([#40](https://github.com/BradHudsonGrant/RESONANCE/issues/40)).
- [x] The wave component ported, with its frame cost measured ([#17](https://github.com/BradHudsonGrant/RESONANCE/issues/17)). Evidence: merged in [#42](https://github.com/BradHudsonGrant/RESONANCE/pull/42); the empty library shows it, and its longest frame over 3,000 was 0.4 ms of UI-thread time against a 1 ms budget ([benchmarks/wave.md](benchmarks/wave.md)).
- [x] Tauri shell, `just app` and Windows installer ([#20](https://github.com/BradHudsonGrant/RESONANCE/issues/20)). Evidence: merged in [#39](https://github.com/BradHudsonGrant/RESONANCE/pull/39); `just installer` built a 3.35 MiB setup, and the installed app scanned the 50 fixture tracks and kept them after a restart ([benchmarks/native-shell.md](benchmarks/native-shell.md)).
- [x] Playwright suite against the real core ([#21](https://github.com/BradHudsonGrant/RESONANCE/issues/21)). Evidence: merged in [#45](https://github.com/BradHudsonGrant/RESONANCE/pull/45); two tests scan a generated folder through the page, select a track, see the inspector fill and see a missing folder reported, locally and in CI.

Docs:

- [x] Architecture and the first decision records ([#2](https://github.com/BradHudsonGrant/RESONANCE/issues/2)). Evidence: merged in [#24](https://github.com/BradHudsonGrant/RESONANCE/pull/24).
- [x] Design docs ([#3](https://github.com/BradHudsonGrant/RESONANCE/issues/3)). Evidence: merged in [#25](https://github.com/BradHudsonGrant/RESONANCE/pull/25).
- [x] Notes from the previous app ([#4](https://github.com/BradHudsonGrant/RESONANCE/issues/4)). Evidence: merged in [#26](https://github.com/BradHudsonGrant/RESONANCE/pull/26).
- [x] README and contributing guide ([#5](https://github.com/BradHudsonGrant/RESONANCE/issues/5)). Evidence: merged in [#27](https://github.com/BradHudsonGrant/RESONANCE/pull/27).
- [x] Product overview and this roadmap ([#1](https://github.com/BradHudsonGrant/RESONANCE/issues/1)). Evidence: merged in [#28](https://github.com/BradHudsonGrant/RESONANCE/pull/28).
- [x] README finished with a screenshot, install and build steps ([#22](https://github.com/BradHudsonGrant/RESONANCE/issues/22)). Evidence: merged in [#57](https://github.com/BradHudsonGrant/RESONANCE/pull/57); `docs/images/library.png` (112 KiB) shows the 100,000-track synthetic library and inspector, and a fresh worktree followed the install and build steps through `just verify`.

Measure and release:

- [x] `resonance bench` and the first budget measurements ([#19](https://github.com/BradHudsonGrant/RESONANCE/issues/19)). Evidence: merged in [#56](https://github.com/BradHudsonGrant/RESONANCE/pull/56); `just bench` measured every budget on 13 November 2026 and wrote [benchmarks/budgets-v0.1.0.md](benchmarks/budgets-v0.1.0.md). Cold start (0.41 s), idle memory (101 MB) and the wave (0.2 ms) are met. The table, the Mix view and audio stay open in [#40](https://github.com/BradHudsonGrant/RESONANCE/issues/40), [#46](https://github.com/BradHudsonGrant/RESONANCE/issues/46) and [#47](https://github.com/BradHudsonGrant/RESONANCE/issues/47), and the UI thread at startup (22.0 ms) in [#55](https://github.com/BradHudsonGrant/RESONANCE/issues/55).
- [x] Release v0.1.0 ([#23](https://github.com/BradHudsonGrant/RESONANCE/issues/23)). Evidence: merged in [#59](https://github.com/BradHudsonGrant/RESONANCE/pull/59) and [#60](https://github.com/BradHudsonGrant/RESONANCE/pull/60); [`v0.1.0`](https://github.com/BradHudsonGrant/RESONANCE/releases/tag/v0.1.0) is tagged on `master` and published as a pre-release with `Resonance_0.1.0_x64-setup.exe` (3.76 MiB), and the installed build passed the smoke test ([benchmarks/native-shell.md](benchmarks/native-shell.md)).

Accept:

- [x] Every budget that can be measured at this stage has a number recorded in `docs/benchmarks/`. Evidence: [benchmarks/budgets-v0.1.0.md](benchmarks/budgets-v0.1.0.md) has a number for seven of the eight budgets and lists text search as not measurable until M2.
- [x] The Mix spike meets its budget. Evidence: full-window Mix view frame rate on large canvases is settled in [#71](https://github.com/BradHudsonGrant/RESONANCE/pull/71) ([#46](https://github.com/BradHudsonGrant/RESONANCE/issues/46)), and the 256-sample audio buffer is settled in [#105](https://github.com/BradHudsonGrant/RESONANCE/pull/105) and [#140](https://github.com/BradHudsonGrant/RESONANCE/pull/140) ([#47](https://github.com/BradHudsonGrant/RESONANCE/issues/47): WASAPI exclusive mode at a 256-frame period inside a 256-frame buffer completed a full hour, `3,600 s` and `675,010` callbacks, with `0` underruns, `1` late callback, `0` starved callbacks, `0` stream errors and a `0.34 ms` longest callback in [benchmarks/mix-view.md](benchmarks/mix-view.md)), alongside the table scroll frame budget ([#40](https://github.com/BradHudsonGrant/RESONANCE/issues/40), settled in [#70](https://github.com/BradHudsonGrant/RESONANCE/pull/70)) and startup UI-thread task ([#55](https://github.com/BradHudsonGrant/RESONANCE/issues/55), cut to 27.3–29.5 ms in [#72](https://github.com/BradHudsonGrant/RESONANCE/pull/72) and 20.2–26.9 ms in [#102](https://github.com/BradHudsonGrant/RESONANCE/pull/102)).
- [x] A UI change shows up in the browser without a Rust build. Evidence: on 13 November 2026, with `just ui` and `just serve` running, an edit to `App.svelte` showed in the open page without a reload, and `just serve` built nothing.
- [x] A tagged build installs and runs on the laptop, scans the fixture folder and shows the tracks. Evidence: `Resonance_0.1.0_x64-setup.exe` from the [`v0.1.0`](https://github.com/BradHudsonGrant/RESONANCE/releases/tag/v0.1.0) release installed to `%LOCALAPPDATA%\Resonance\resonance-app.exe`, scanned `fixtures-local` (50 tracks) through the scan form, and kept all 50 tracks after closing and reopening ([benchmarks/native-shell.md](benchmarks/native-shell.md)).
- [x] The release page exists with an installer. Evidence: [`v0.1.0`](https://github.com/BradHudsonGrant/RESONANCE/releases/tag/v0.1.0) is published with `Resonance_0.1.0_x64-setup.exe` (3.76 MiB) attached.

## M1 Design, v0.2.0

[Milestone on GitHub](https://github.com/BradHudsonGrant/RESONANCE/milestone/14)

The two concept boards become the design target, with `concept-dark.png` leading. The shell and the existing views are rebuilt to them before the library work, so the library screen is built once.

- [x] The design spec from both boards, with an ADR for the change ([#49](https://github.com/BradHudsonGrant/RESONANCE/issues/49)). Evidence: merged in [#58](https://github.com/BradHudsonGrant/RESONANCE/pull/58); [design/visual-language.md](design/visual-language.md), [design/components.md](design/components.md), [design/ux.md](design/ux.md), [design/shell.md](design/shell.md), [design/library.md](design/library.md), [design/mix.md](design/mix.md) and [design/contrast.md](design/contrast.md) specify every element from both boards with PIL measurements, component layers and responsive rules, and [adr/0012-concept-boards-as-design-target.md](adr/0012-concept-boards-as-design-target.md) records the decision.
- [x] The primitives and micro elements to the spec, shown in `/design.html` ([#50](https://github.com/BradHudsonGrant/RESONANCE/issues/50)). Evidence: merged in [#61](https://github.com/BradHudsonGrant/RESONANCE/pull/61); `tokens.css`, the Layer 1 primitives in `ui/src/lib/design/`, `Waveform.svelte` and shared-renderer `Thumb` bitmaps render in both themes on `/design.html`, every colour pair passes [design/contrast.md](design/contrast.md), and five `measureWave()` runs stayed at 0.0 ms median (0.4 ms longest) in [benchmarks/wave.md](benchmarks/wave.md).
- [x] The app shell to the spec ([#51](https://github.com/BradHudsonGrant/RESONANCE/issues/51), [#64](https://github.com/BradHudsonGrant/RESONANCE/issues/64)). Evidence: merged in [#63](https://github.com/BradHudsonGrant/RESONANCE/pull/63) and [#68](https://github.com/BradHudsonGrant/RESONANCE/pull/68); TopBar, collapsible Sidebar, CommandBar, TransitionDock, Deck cards, PlayerBar, Inspector and SettingsSheet sit in `App.svelte` per [design/shell.md](design/shell.md), `Rail.svelte` is removed, unit and 15 browser tests pass across six viewports in both themes, and five 240 Hz mains-power `measureTableScroll()` runs in the native release app stayed under 8.5 ms in [benchmarks/library-table.md](benchmarks/library-table.md).
- [x] The Library and Mix views to the spec ([#52](https://github.com/BradHudsonGrant/RESONANCE/issues/52)). Evidence: merged in [#69](https://github.com/BradHudsonGrant/RESONANCE/pull/69); `Library.svelte`, `TrackTable.svelte`, `columns.ts`, `Inspector.svelte`, `Mix.svelte`, `Deck.svelte`, `Waveform.svelte` and `renderer.ts` match [design/library.md](design/library.md) and [design/mix.md](design/mix.md) in both themes, unit and browser suites pass, and six 240 Hz mains-power `measureMix()` runs stayed at or under 8.5 ms (`2.03 ms` longest UI task, `0` audio underruns) in [benchmarks/mix-view.md](benchmarks/mix-view.md).
- [x] Release v0.2.0 ([#77](https://github.com/BradHudsonGrant/RESONANCE/issues/77)). Evidence: merged in [#78](https://github.com/BradHudsonGrant/RESONANCE/pull/78) and [#79](https://github.com/BradHudsonGrant/RESONANCE/pull/79); [`v0.2.0`](https://github.com/BradHudsonGrant/RESONANCE/releases/tag/v0.2.0) is tagged on `master` and published as a pre-release with `Resonance_0.2.0_x64-setup.exe` (3.78 MiB), and the installed build passed the smoke test ([benchmarks/native-shell.md](benchmarks/native-shell.md)).

Accept:

- [x] Each built screen, set beside the boards, matches the spec in both themes ([#73](https://github.com/BradHudsonGrant/RESONANCE/issues/73)). Evidence: merged in [#74](https://github.com/BradHudsonGrant/RESONANCE/pull/74); `/design.html`, Library (empty and populated with the 50 `fixtures-local` tracks and Inspector open) and Mix (two tracks loaded) were rendered in Edge at 1586 by 992 in dark and light themes and checked directly beside `concept-dark.png`, `concept are and design 2.png` and [design/](design/) on 15 November 2026.
- [x] Every element on the boards is built, scheduled for a named later milestone, or left out with the reason ([#73](https://github.com/BradHudsonGrant/RESONANCE/issues/73)). Evidence: merged in [#74](https://github.com/BradHudsonGrant/RESONANCE/pull/74); every region, primitive and micro element from both boards is either rendered in M1, scheduled for its milestone (M2 to M12) in interface tooltips and [design/shell.md](design/shell.md), [design/library.md](design/library.md) and [design/mix.md](design/mix.md), or left out with the reason in [adr/0012-concept-boards-as-design-target.md](adr/0012-concept-boards-as-design-target.md) and [design/library.md](design/library.md#left-out-from-the-board).
- [x] The frame budgets for the library table ([#40](https://github.com/BradHudsonGrant/RESONANCE/issues/40)) and the Mix view ([#46](https://github.com/BradHudsonGrant/RESONANCE/issues/46)) are measured again. Evidence: merged in [#70](https://github.com/BradHudsonGrant/RESONANCE/pull/70), [#71](https://github.com/BradHudsonGrant/RESONANCE/pull/71) and [#72](https://github.com/BradHudsonGrant/RESONANCE/pull/72); five 240 Hz mains-power release scroll runs on 100,000 rows stayed at a 4.2 ms median and 8.5 ms longest frame ([benchmarks/library-table.md](benchmarks/library-table.md)), a three-minute (42,857-frame) maximised Mix run at 2178 by 276 device pixels stayed at a 4.2 ms median, 8.4 ms 99th percentile and 8.8 ms longest frame with 0 audio underruns ([benchmarks/mix-view.md](benchmarks/mix-view.md)), and cold start (0.42 s), idle memory (130 MB), the wave (0.2 ms) and the startup UI-thread trace (27.3–29.5 ms, open in [#55](https://github.com/BradHudsonGrant/RESONANCE/issues/55)) are recorded in [benchmarks/native-shell.md](benchmarks/native-shell.md).

## M2 Library, v0.3.0

- [x] Sources with subfolder toggles and watching ([#80](https://github.com/BradHudsonGrant/RESONANCE/issues/80)). Evidence: merged in [#81](https://github.com/BradHudsonGrant/RESONANCE/pull/81); per-source `include_subfolders`, `watch`, recursive subfolder toggles and the editable `ignored_folder` list live in `0002_sources.sql` and `SourcesSettings.svelte`, `SourceWatcher` (`notify` `8.2.2`, [ADR 0013](adr/0013-filesystem-watching-with-notify.md)) coalesces filesystem events into read-only scans and pushes `library_changed` revisions so open tables refresh in place, verified by Rust integration tests and Playwright browser tests.
- [x] Identity by audio hash and fingerprint ([#82](https://github.com/BradHudsonGrant/RESONANCE/issues/82)). Evidence: merged in [#83](https://github.com/BradHudsonGrant/RESONANCE/pull/83); `0003_identity.sql`, `crates/core/src/identity.rs` and `crates/library/src/identity.rs` store BLAKE3 `byte_hash`, full-scale `i32` little-endian `audio_hash` (`blake3` `1.8.7`, `symphonia` `0.6.1` with `gapless` and `verify` enabled), 120-second `rusty-chromaprint` `0.3.0` (`preset_test2`) fingerprints and `AssetAlignment` (`offset_samples`, `tempo_ratio`), while `IdentityWorker` decodes in the background (`809.1 MB/s` across 12 threads, `2.3 min` projected for `113 GB`, `49/49` `fpcalc` wire parity and `0.9924` median bitwise agreement in [ADR 0004](adr/0004-identity-model.md) and [benchmarks/identity.md](benchmarks/identity.md)).
- [x] Text search, filters, sort ([#86](https://github.com/BradHudsonGrant/RESONANCE/issues/86), [#92](https://github.com/BradHudsonGrant/RESONANCE/issues/92)). Evidence: merged in [#91](https://github.com/BradHudsonGrant/RESONANCE/pull/91) and [#93](https://github.com/BradHudsonGrant/RESONANCE/pull/93); `0004_search_and_sort.sql`, `0005_asset_fts_delete_trigger.sql`, `crates/core/src/search.rs`, `crates/db/src/search.rs`, `CommandBar.svelte`, `FilterDrawer.svelte`, `TrackTable.svelte` and `Inspector.svelte` add SQLite `FTS5` (`unicode61 remove_diacritics 2`) search with single-in-flight coalescing and automatic delete cleanup, `All tracks`/`Favourites`/`Recent` pills with `track.favourite` toggles, BPM, key, year, label and format drawer filters, `/ bpm` command filtering and sortable paged headers (`#`, `Title`, `Artist`, `BPM`, `Key`, `Time`), verified by Rust workspace, Vitest and Playwright E2E tests.
- [x] Collections ([#87](https://github.com/BradHudsonGrant/RESONANCE/issues/87), [#95](https://github.com/BradHudsonGrant/RESONANCE/issues/95)). Evidence: merged in [#94](https://github.com/BradHudsonGrant/RESONANCE/pull/94) and [#96](https://github.com/BradHudsonGrant/RESONANCE/pull/96); `0006_collections.sql`, `crates/core/src/collections.rs`, `crates/db/src/collections.rs`, `crates/db/src/search.rs` and `crates/api/src/collections.rs` store `track_id`-keyed collections and stable item positions across moves and rescans, while `Sidebar.svelte`, `Library.svelte`, `CollectionMenu.svelte`, `TrackTable.svelte` and `Inspector.svelte` provide sidebar CRUD, safe delete confirmation, keyboard menu navigation, collapsed-rail active state, multi-select assignment and shortcuts (`c`, `Delete`/`Backspace`), verified by `crates/db/tests/collections.rs`, `crates/api/tests/collections_command.rs`, Vitest and Playwright browser tests.
- [x] Preview playback ([#88](https://github.com/BradHudsonGrant/RESONANCE/issues/88)). Evidence: merged in [#97](https://github.com/BradHudsonGrant/RESONANCE/pull/97); `crates/engine/src/preview.rs`, `crates/engine/src/output.rs` and `crates/engine/src/reader.rs` stream Symphonia packets (`OffsetFile` for ID3v2-prefixed MP4 files) through `rubato::SincFixedIn` into a lock-free `rtrb` ring buffer mixed on the shared output with a 5 ms gain ramp and zero callback allocations or locks, while `crates/api`, `preview.svelte.ts`, `PlayerBar.svelte`, `TrackTable.svelte`, `Inspector.svelte` and `App.svelte` add IPC commands, 144-byte telemetry frames, row/Inspector/double-click/`Space` playback, interactive `ScrubBar` seeking, volume/mute controls and automatic Mix handoff, verified by `resonance-engine`, `resonance-api`, Vitest and Playwright browser tests.
- [x] Missing files and relink ([#89](https://github.com/BradHudsonGrant/RESONANCE/issues/89)). Evidence: merged in [#98](https://github.com/BradHudsonGrant/RESONANCE/pull/98); `0007_missing_files.sql`, `crates/core/src/identity.rs`, `crates/db/src/identity.rs` and `crates/library/src/relink.rs` keep missing tracks in the library with `asset.missing_since`, rank candidate replacements across sources or chosen folders by `byte_hash`, `audio_hash` and Chromaprint similarity (`>= 0.85` within `3.0 s`), and relink or merge scanned duplicates without losing `track_id`, favourites or collection memberships, while `crates/api/src/relink.rs`, `app/src/main.rs` (`rfd`), `RelinkSheet.svelte`, `FilterDrawer.svelte`, `TrackTable.svelte` and `Inspector.svelte` add missing indicators, one-click and manual relinking with mismatch confirmation, and quick row selection/deselection, verified by `crates/library/tests/relink.rs`, `resonance-api`, Vitest and Playwright browser tests.
- [x] Activity with a persistent job queue ([#90](https://github.com/BradHudsonGrant/RESONANCE/issues/90)). Evidence: merged in [#101](https://github.com/BradHudsonGrant/RESONANCE/pull/101); `0008_jobs.sql`, `crates/core/src/jobs.rs`, `crates/db/src/jobs.rs` and `crates/jobs` store tiered `queued`, `running`, `completed`, `failed` and `cancelled` jobs with startup crash recovery, coalescing, cancellation, retry, finished-history clearing and Mix playback backoff (`Mix::any_deck_playing`), while `crates/api/src/jobs.rs`, `TopBar.svelte` and `ActivitySheet.svelte` stream `activity_changed` progress and controls, verified by `crates/jobs/tests/queue.rs`, `crates/api/tests/jobs_command.rs`, Vitest and Playwright browser tests.
- [x] Release v0.3.0 ([#106](https://github.com/BradHudsonGrant/RESONANCE/issues/106)). Evidence: merged in [#118](https://github.com/BradHudsonGrant/RESONANCE/pull/118) and [#121](https://github.com/BradHudsonGrant/RESONANCE/pull/121); [`v0.3.0`](https://github.com/BradHudsonGrant/RESONANCE/releases/tag/v0.3.0) is tagged on `master` and published as a pre-release with `Resonance_0.3.0_x64-setup.exe` (4.55 MiB), the end-of-M2 budgets are in [benchmarks/budgets-v0.3.0.md](benchmarks/budgets-v0.3.0.md), and the installed build passed the smoke test ([benchmarks/native-shell.md](benchmarks/native-shell.md)).

Accept:

- [x] A scan of 3,000 files stays responsive throughout ([#90](https://github.com/BradHudsonGrant/RESONANCE/issues/90)). Evidence: merged in [#101](https://github.com/BradHudsonGrant/RESONANCE/pull/101); `scan_chunked` in `crates/library/src/scan.rs` walks folders and reads tags outside the `Database` mutex, commits `200` files per SQLite WAL transaction, commits `16` identity results per transaction and serves `/core` WebSocket calls concurrently, keeping concurrent `tracks` reads at `1.4`–`1.9 ms` median (`2.2`–`6.6 ms` p95), `FTS5` searches at `1.0`–`2.4 ms` median (`2.5`–`11.1 ms` p95), and `888` active scrolling frames at a `6.1 ms` median (`12.4 ms` longest frame) across three `3,000`-file (`1.059 GB`) release runs in [benchmarks/scan-responsiveness.md](benchmarks/scan-responsiveness.md).
- [x] Renaming or moving a file outside the app keeps its identity ([#82](https://github.com/BradHudsonGrant/RESONANCE/issues/82)). Evidence: merged in [#83](https://github.com/BradHudsonGrant/RESONANCE/pull/83); `scan` and `IdentityWorker` reconcile unseen paths by `byte_hash` and `audio_hash` across renames, subfolder moves, cross-source moves and lossless WAV-to-FLAC retags while leaving live duplicates untouched, verified by `crates/library/tests/identity.rs`, `crates/api/src/lib.rs` and `ui/e2e/library.e2e.ts`.
- [x] A synthetic 100,000-row library scrolls and searches smoothly, with numbers recorded ([#86](https://github.com/BradHudsonGrant/RESONANCE/issues/86), [#92](https://github.com/BradHudsonGrant/RESONANCE/issues/92)). Evidence: merged in [#91](https://github.com/BradHudsonGrant/RESONANCE/pull/91) and [#93](https://github.com/BradHudsonGrant/RESONANCE/pull/93); against `100,000` synthetic tracks in headless Edge and release `resonance`, FTS5, filter drawer, pill, `50,000`-row offset, facet and column-sort queries ran in `0.9`–`23.8 ms` median (`<= 25.4 ms` p95, inside `< 50 ms`), live `CommandBar` keystroke-to-DOM updates ran in `6.7`–`14.6 ms` median (`<= 21.8 ms` p95), and `6,000` scroll frames held a `4.2 ms` median and `8.6 ms` longest frame inside the `16 ms` ceiling in [benchmarks/library-table.md](benchmarks/library-table.md).

## M3 Identify and tag, v0.4.0

- [x] The identification pipeline with free providers ([#108](https://github.com/BradHudsonGrant/RESONANCE/issues/108)). Evidence: merged in [#124](https://github.com/BradHudsonGrant/RESONANCE/pull/124); `crates/identify` runs the six steps over AcoustID, MusicBrainz, Discogs and pasted Bandcamp pages through `ureq` ([ADR 0017](adr/0017-identification-providers-over-ureq.md)), with a limiter per provider and a 30-day `provider_cache`; fixture tests cover every step, early stop, missing-key skips, pacing, cache hits and radio edit against extended mix, and live checks against MusicBrainz and Discogs pass.
- [x] Staging with per-field diff ([#109](https://github.com/BradHudsonGrant/RESONANCE/issues/109)). Evidence: merged in [#125](https://github.com/BradHudsonGrant/RESONANCE/pull/125); `proposed_tag` and `user_tag` with the user's value over the file's ([ADR 0018](adr/0018-tag-layers-and-precedence.md)), so an edit or accepted proposal reaches sort, filters and search at once; tests cover accept into the user layer, user values surviving a full re-run, and threshold accept skipping user-held and low-confidence fields; the staging diff opens in 19.86 ms at worst over 100,000 tracks ([staging.md](benchmarks/staging.md)).
- [x] Writing tags ([#128](https://github.com/BradHudsonGrant/RESONANCE/issues/128)). Evidence: merged in [#129](https://github.com/BradHudsonGrant/RESONANCE/pull/129); ID3v2.3 for MP3, WAV and AIFF, Vorbis comments for FLAC and MP4 atoms for M4A through a checked copy that must decode to the same audio hash ([ADR 0019](adr/0019-writing-tags-into-files.md)); each apply is one `operation` journal row with undo; tests write and undo all five formats and show `PRIV`, custom text and covers survive, the audio hash is unchanged, and leading-ID3v2 M4As and files changed since the scan are refused untouched.
- [x] Filename templates ([#111](https://github.com/BradHudsonGrant/RESONANCE/issues/111)). Evidence: merged in [#130](https://github.com/BradHudsonGrant/RESONANCE/pull/130); `crates/core/src/template.rs` builds names from tags with empty tokens and brackets collapsed, forbidden characters, trailing dots and Windows device names handled, and a 259-unit path limit ([ADR 0020](adr/0020-renaming-files-from-templates.md)); the Rename sheet previews the selection, view or whole library, renames in place as one journaled operation, and runs batches over 200 files in Activity; tests cover empty tokens, reserved and trailing-dot names, a case-only rename on NTFS, a blocked collision, undo, and a 201-file job, and a browser test renames a real file and undoes it.
- [x] Artwork ([#133](https://github.com/BradHudsonGrant/RESONANCE/issues/133)). Evidence: merged in [#134](https://github.com/BradHudsonGrant/RESONANCE/pull/134); the scan reads each file's front cover into an `artwork` folder beside `library.db`, one file per BLAKE3 hash, so an album's tracks share one picture ([ADR 0021](adr/0021-artwork-store-and-layers.md)); identification stages Cover Art Archive and Discogs covers, fetched once per release, for tracks without one; a picked or accepted picture is written into MP3, WAV, AIFF, FLAC and M4A files with undo and an unchanged audio hash; the inspector and player bar load pictures by hash from `/artwork/<hash>` or `artwork://<hash>`, with the dot wave when there is none, verified by Rust tests in `db`, `library`, `identify` and `api` and a browser test against a real core.
- [x] The Prep space ([#116](https://github.com/BradHudsonGrant/RESONANCE/issues/116)). Evidence: merged in [#139](https://github.com/BradHudsonGrant/RESONANCE/pull/139); `docs/design/prep.md`, `crates/core/src/prep.rs`, `crates/db/src/prep.rs`, `crates/api/src/prep.rs` and `ui/src/lib/prep/` (`Prep.svelte`, `BatchTagSheet.svelte`, `WriteTagsSheet.svelte`) provide the two-column queue and diff workspace (`2` and `Ctrl+2`), local filename and tag-cleanup staging, keyboard-only accept (`Enter`), inline edit (`E`), skip (`S`), `Shift+A` threshold accept (`>= 90%`), release grouping (`G`), batch tools (DJ-aware case fixing, find and replace, multi-track field edit, apply release fields across an album or folder), and `Send these to Prep` from `Library`, verified by Rust, Vitest and Playwright browser tests.
- [x] Library columns: choose, order, resize, wrap and sort by any tag ([#113](https://github.com/BradHudsonGrant/RESONANCE/issues/113)). Evidence: merged in [#135](https://github.com/BradHudsonGrant/RESONANCE/pull/135); the rules are in `crates/core/src/columns.rs` and the layout is kept in `library.db`; every column sorts from an index, and a tag without a column sorts from `asset_tag_value` ([ADR 0022](adr/0022-library-columns-and-sort-paths.md)); on 100,000 tracks every fixed-column sort and the tag sort answer inside 50 ms and at 1,440 by 900 the table scrolls at the display's 240 Hz with no frame over 12.6 ms with every column and with wrap on ([library-table.md](benchmarks/library-table.md)), while a fast fling at 2,560 by 1,440 with 14 columns in view is open in [#136](https://github.com/BradHudsonGrant/RESONANCE/issues/136); Rust, Vitest and a browser test cover choosing, moving, sizing, wrap and keyboard sort.
- [x] Auto-preview while moving through the table ([#114](https://github.com/BradHudsonGrant/RESONANCE/issues/114)). Evidence: merged in [#137](https://github.com/BradHudsonGrant/RESONANCE/pull/137); the start point and focus rules are in `crates/core/src/preview.rs` and the setting is kept in `library.db`; one focus call is in flight with only the latest row waiting, and the engine decodes only the newest load; from a key press to the next track's first frame at the output the slowest of 60 swaps took 23 ms against 150 ms ([auto-preview.md](benchmarks/auto-preview.md)); Rust, Vitest and a browser test cover the swap, the coalescing, the toggle and arrowing through.
- [x] Filters on any field, missing-tag filters and a quick filters bar ([#115](https://github.com/BradHudsonGrant/RESONANCE/issues/115)). Evidence: merged in [#138](https://github.com/BradHudsonGrant/RESONANCE/pull/138); the condition model, command-bar `/` parser and quick-filter usage ranking live in `crates/core/src/filter.rs` and `crates/core/src/quick_filters.rs`, and schema v16 (`0016_filters.sql`) adds `asset_tag_missing`, `title_tagged`, `asset_missing_artwork`, `filter_use`, `quick_filter` and `smart_view`; on 100,000 tracks every condition type and two three-condition combinations run in 4.6 to 48.7 ms median without reading `file_tag` ([library-table.md](benchmarks/library-table.md)); Rust, Vitest and a browser test cover missing genre, header and command-bar filters, pinning, recommendations and smart views.
- [x] A place in Settings to enter provider keys (AcoustID, Discogs, any paid provider), kept in the OS credential store ([#122](https://github.com/BradHudsonGrant/RESONANCE/issues/122)). Evidence: merged in [#123](https://github.com/BradHudsonGrant/RESONANCE/pull/123); the Providers section in Settings saves and clears the AcoustID key, Discogs token and AudD token through `keyring-core` ([ADR 0016](adr/0016-provider-keys-in-the-os-credential-store.md)), replies carry only `configured`, and Rust, Vitest and Playwright tests pass, with a round trip through Windows Credential Manager.

Accept:

- [x] A batch of 50 mixed files goes from untagged to tagged using the keyboard only ([#116](https://github.com/BradHudsonGrant/RESONANCE/issues/116)). Evidence: merged in [#139](https://github.com/BradHudsonGrant/RESONANCE/pull/139); `ui/e2e/library.e2e.ts` creates 50 untagged mixed WAV and AIFF files, opens `Prep` with `2`, advances with `ArrowDown` inside one 16 ms frame, accepts 49 high-confidence tracks with `Shift+A`, edits the remaining track inline with `E`, `ArrowDown` and `Enter`, and writes all 50 files to disk with `W` and `Enter` with zero mouse clicks.
- [x] Hit rates per pipeline step are measured on the local fixtures. Evidence: [benchmarks/identify.md](benchmarks/identify.md); on the 50 fixtures the fingerprint found candidates for 23 of 49 tracks and made 22 confident, the name searches 17 of 25 and 8, and the check by ear 4 of 8 and 1, for 35 matched and 31 confident, 26 of them confirmed by audio.
- [x] User edits survive a re-run. Evidence: `user_values_survive_a_full_rerun_and_conflicting_proposals_show_as_locked` in `crates/identify/tests/cascade.rs` sets a value by hand, runs the full online pass again and shows the user's value kept with the new proposal held as locked; the Prep stage rules treat a field the user set as decided ([#153](https://github.com/BradHudsonGrant/RESONANCE/pull/153)), verified in `crates/db/tests/tag_layers.rs`.

## M4 Quality and replace, v0.5.0

- [x] Integrity and transcode checks ([#160](https://github.com/BradHudsonGrant/RESONANCE/issues/160)). Evidence: merged in [#164](https://github.com/BradHudsonGrant/RESONANCE/pull/164); the identity decode also measures loudness, loudness range, true peak, crest factors, clipping, dropouts and the high end of the spectrum, judged by `crates/core/src/quality.rs` into confirmed or likely flags with a reason, and stored in `asset_quality` and `quality_flag` ([ADR 0025](adr/0025-quality-checks-in-the-identity-decode.md)); `crates/library/tests/quality.rs` shows a truncated WAV and a bad FLAC MD5 confirmed damaged, a hard-clipped sine confirmed clipping, a spliced gap a likely dropout, a 16 kHz brickwall FLAC a likely transcode and a 12 dB per octave roll-off left alone; the check ran cleanly over the 50 local fixtures, and the Quality filter, Inspector and Prep show the flags.
- [x] Duplicates and versions ([#162](https://github.com/BradHudsonGrant/RESONANCE/issues/162)). Evidence: merged in [#165](https://github.com/BradHudsonGrant/RESONANCE/pull/165); `classify_asset_pair` in `crates/core/src/duplicates.rs` sorts two files into same file, same audio, another encode (Chromaprint agreement of at least 0.88 within 2.5 s and the same mix name) or a different version, ranks copies by flags, lossless and bitrate, and never calls a version a duplicate ([ADR 0026](adr/0026-copies-and-versions.md)); `crates/library/tests/copies.rs` shows a byte copy, a FLAC of the same WAV and a padded re-encode sorted into the three copy tiers and keeping one copy moving the others to the bin with collections and favourite kept; the Inspector and Prep list copies and versions, and Prep asks once more before moving anything.
- [x] The replace flow with alignment ([#161](https://github.com/BradHudsonGrant/RESONANCE/issues/161)). Evidence: merged in [#171](https://github.com/BradHudsonGrant/RESONANCE/pull/171); `crates/library/src/align.rs` lines files up through onset-envelope candidates and a high-passed sample cross-correlation with parabolic peak fitting, with a speed ratio when the ends drift, and cues in a new `cue` table stay in track time while a replace sets the new file's alignment and marks them carried over, check ([ADR 0028](adr/0028-replace-alignment-and-ffmpeg.md)); Apply is one journaled operation that places the file under the template, merges and writes tags, keeps the track and its collections and bins the old file, and Convert and Repair run an FFmpeg found on the machine with every result decoded and fingerprinted before it is offered; the Replace sheet opens from the Inspector or a dropped file, and Settings shows FFmpeg.
- [x] Journal, undo and trash ([#163](https://github.com/BradHudsonGrant/RESONANCE/issues/163)). Evidence: merged in [#168](https://github.com/BradHudsonGrant/RESONANCE/pull/168); operations made of file steps write their whole plan and inverse steps to `operation_step` before any file is touched and move through pending, executing, applied, undone or rolled back ([ADR 0027](adr/0027-operation-steps-and-recovery.md)); Move to bin in the Library sends files to the Recycle Bin or the desktop trash with a confirm, offers Delete for good only when the bin refuses a file, and History undoes any change; `deleting_to_the_bin_and_undoing_puts_files_and_tracks_back` in `crates/library/tests/journal.rs` restores two files from the real Recycle Bin with their bytes, tracks, collection and favourite, and `crates/api/tests/delete_command.rs` and a browser check against a real core run the same flow.
- [x] The adapter interface, plus M3U ([#158](https://github.com/BradHudsonGrant/RESONANCE/issues/158)). Evidence: merged in [#172](https://github.com/BradHudsonGrant/RESONANCE/pull/172); `ExternalLibraryAdapter` in `crates/integrations` detects, reads, previews and applies, and every apply backs up first, reads back and restores on a failed check ([ADR 0029](adr/0029-external-library-adapters-and-m3u.md)); M3U and M3U8 playlists import as read-only mirror collections, renames and replaces queue path changes in `pending_external_change`, and any collection exports to M3U8; `crates/api/tests/playlists_command.rs` and a browser check against a real core import an M3U8, replace an MP3 with a FLAC, apply the queued path change with a backup and export a collection.

Accept:

- [x] On synthetic pairs with known offsets the measured alignment is within 1 ms. Evidence: `crates/library/tests/align.rs` measures 0.5, 3.2 and 47.8 ms shifts, a 48 kHz FLAC and a 128 kbps LAME MP3 with encoder padding against a FLAC at most 0.0003 ms out ([#171](https://github.com/BradHudsonGrant/RESONANCE/pull/171)).
- [x] Replacing an MP3 with a FLAC of the same recording updates collections and lands fixture cues within 5 ms. Evidence: `replacing_an_mp3_with_a_flac_keeps_the_track_and_lands_cues_then_undo_restores_it` in `crates/library/tests/replace.rs` keeps the track in its collection and lands three cues 0.0005 ms from their beats in a FLAC that starts 47.8 ms later ([#171](https://github.com/BradHudsonGrant/RESONANCE/pull/171)).
- [x] A different-length file is recognised as a different version. Evidence: `a_radio_edit_and_an_extended_mix_of_one_stem_are_versions_and_never_removed` in `crates/library/tests/copies.rs` sorts a 3-minute radio edit and a 6-minute extended mix cut from one stem, and the same title 10 s longer, as different versions, and refuses to keep one in place of another ([#165](https://github.com/BradHudsonGrant/RESONANCE/pull/165)).
- [x] Undo restores everything. Evidence: the same test undoes the replace, bringing the MP3 back from the Recycle Bin with the same hash, with its tags, user value, cues, alignment and collection ([#171](https://github.com/BradHudsonGrant/RESONANCE/pull/171)).
- [x] A crash mid-operation recovers cleanly. Evidence: `crates/library/tests/journal.rs` stops a replace-shaped plan during the staging copy, after it, after the move into place, after the database update and before the bin; reopening the database and recovering leaves no temp files, the old file's hash unchanged and its track shown, a crash after the file reached the bin finishes the operation with undo intact, and stopped tag writes and renames lose their working copy or get their old name back ([#168](https://github.com/BradHudsonGrant/RESONANCE/pull/168)).

## M5 Analysis, v0.6.0

- [x] ONNX runtime and model registry ([#179](https://github.com/BradHudsonGrant/RESONANCE/issues/179)). Evidence: merged in [#180](https://github.com/BradHudsonGrant/RESONANCE/pull/180); `crates/analysis` runs ONNX Runtime 1.31 through `ort` `=2.0.0-rc.15`, trying TensorRT, then CUDA, then the CPU ([ADR 0002](adr/0002-model-runtime.md)), and its registry keeps a download only when its size and SHA-256 match and refuses non-commercial models unless they are allowed; schema v27 (`0027_analysis.sql`) adds `analysis_run` keyed by audio hash, analyser, version and settings hash, with automatic results keyed by audio hash and corrections keyed by track; tests run a two-node graph on the CPU, reject changed and wrong-sized weights, find the run after a rename and a retag, keep a user's grid over a new estimate and hold the GPU for one job at a time.
- [x] Beats, downbeats and tempo ([#189](https://github.com/BradHudsonGrant/RESONANCE/issues/189)). Evidence: merged in [#190](https://github.com/BradHudsonGrant/RESONANCE/pull/190); `Beat This!` `final0` (MIT) runs through ONNX Runtime on a Rust log-mel front end within 1e-3 of torchaudio, its ONNX export matches the checkpoint within 5.7e-6, and each beat moves onto the steepest rise of the zero-phase envelope under 150 Hz and its upward zero-crossing; `crates/analysis/tests/beats.rs` puts every marker under 1 ms from its kick at 124, 128 and 174 BPM (worst 0.431 ms, with the model and without), keeps bar 1 beat 1 on the first kick after a 2-beat pickup, and marks a 125 to 126.5 BPM drift as variable; `crates/core/src/beat_grid.rs` scores the 4 bar phases over the whole track, fits a constant grid to 0.01 BPM when bar tempos stay within 0.08 BPM, and flags grids under 0.75 confidence for a check.
- [x] Key ([#191](https://github.com/BradHudsonGrant/RESONANCE/issues/191)). Evidence: merged in [#192](https://github.com/BradHudsonGrant/RESONANCE/pull/192); `crates/analysis/src/key.rs` takes the tuning offset from the circular mean of harmonic peaks between 100 Hz and 2 kHz, builds chroma above 200 Hz moved by that offset from stretches at least a quarter harmonic, and scores it against natural-minor dance profiles ([ADR 0031](adr/0031-key-profiles-and-tuning.md)), stored in `key_auto`; `crates/analysis/tests/key.rs` reads synthetic A minor as 8A at +1.3 cents, the same chords 32 cents flat as 8A at -30.3 cents, keeps 8A behind a 32-second drum intro and gives a drum tool no key; `crates/core/src/harmony.rs` covers `delta_cents`, the quarter-tone clash, 1A played 5.8% fast sounding in 8A, and Bernardes tonal interval vectors where a semitone cluster raises `D_AB`.
- [x] Loudness and energy ([#193](https://github.com/BradHudsonGrant/RESONANCE/issues/193)). Evidence: merged in [#194](https://github.com/BradHudsonGrant/RESONANCE/pull/194); `crates/core/src/bar_summary.rs` packs each bar into a 48-byte `BarSummary`, 9,216 bytes for 192 bars, stored in `bar_features_auto` with the energy curve, five traits and mastering crest factor in `energy_auto` ([ADR 0032](adr/0032-bar-summary-and-energy-traits.md)); `crates/analysis/tests/bars.rs` reads straight sixteenths at 24.9% and swung ones at 28.6%, LHL syncopation 0 on four-on-the-floor and 5 on a broken beat, sub-bass duty 0.18 for a short kick and 1.0 for a held 808 at 49.9 Hz, and vocal activity 1.0 for a sung vowel with vibrato, 0.45 for a steady lead and 0 for drums.
- [x] Phrases ([#195](https://github.com/BradHudsonGrant/RESONANCE/issues/195)). Evidence: merged in [#196](https://github.com/BradHudsonGrant/RESONANCE/pull/196); `crates/core/src/phrase.rs` finds checkerboard novelty on the low end, tonal interval vectors, drum grid and voice, then names phrases with a semi-Markov programme preferring 8, 16 and 32 bars from Drop 1, and proposes Mix-in, Groove / Bass in, Buildup, Drop 1, Drop 2, Breakdown, Mix-out and a clean drum loop ([ADR 0033](adr/0033-phrases-and-proposed-cues.md)); `crates/analysis/tests/phrases.rs` recovers every boundary of a 112-bar synthetic track (16-bar intro, 8-bar riser, 32-bar drop, 16-bar breakdown, 32-bar drop, 8-bar outro), puts each cue on an upward zero-crossing within 1 ms of its downbeat, Mix-out at bar 88 and an 8-bar loop on the outro; `crates/library/tests/phrase_cues.rs` keeps accepted and hand-placed cues unchanged when a second analysis replaces the proposals.
- [x] Grid editor ([#197](https://github.com/BradHudsonGrant/RESONANCE/issues/197)). Evidence: merged in [#198](https://github.com/BradHudsonGrant/RESONANCE/pull/198); `crates/core/src/grid_edit.rs` shifts, halves, doubles, sets the downbeat, taps a tempo with stray taps dropped and bends drifting grids with warp markers, stored in `beat_grid_user` ([ADR 0034](adr/0034-beat-grid-editor.md)); the preview metronome clicks on each beat's sample without allocating; the Inspector draws the grid over the zoomed waveform, and the Playwright test taps, corrects and reloads a grid.
- [x] Confidence shown throughout ([#201](https://github.com/BradHudsonGrant/RESONANCE/issues/201)). Evidence: merged in [#204](https://github.com/BradHudsonGrant/RESONANCE/pull/204), after the analysis job in [#203](https://github.com/BradHudsonGrant/RESONANCE/pull/203); `crates/core/src/analysis_display.rs` holds the note rules, labels and tuning hint; the Analysed and Unanalysed pills filter in SQL, Energy is a default `MeterBar` column that drops below 820 px, and the Inspector's Analysis section shows the summary, `PhraseStrip` over the energy curve, traits, proposed cues with Accept and Dismiss, at most 3 notes and a Details disclosure; estimated, confirmed and measured values are drawn apart in the table, Inspector, Prep and Mix deck headers, which `ui/e2e/library.e2e.ts` checks in dark, light and forced colours.
- [x] Analysis progress per stage ([#207](https://github.com/BradHudsonGrant/RESONANCE/issues/207)). Evidence: merged in [#208](https://github.com/BradHudsonGrant/RESONANCE/pull/208); `crates/core/src/analysis_stage.rs` holds the stage order and weights, measured on a 4-minute MP3; Activity names the stage and moves the bar as each stage finishes, and the Inspector says a track is queued or analysing and at which stage; a 1-track job showed `Finding beats` and a moving bar 2.6 s after Analyse.
- [x] Analysis speed per track ([#202](https://github.com/BradHudsonGrant/RESONANCE/issues/202)). Evidence: merged in [#213](https://github.com/BradHudsonGrant/RESONANCE/pull/213); the STFT drains once per push and the beat grid, key and bar features share one spectrum pass (`crates/analysis/src/track.rs`), with tests that both give identical results; the mean per track fell from 179 s to 13.3 s on the fixtures and 14.8 s on 100 tracks of a real house library ([benchmarks/analysis.md](benchmarks/analysis.md)), and the analysis budget is in [architecture.md](architecture.md#performance-budgets); `resonance analyse` prints where the beat model runs, the CPU here, with the GPU in [#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212).
- [x] Analysed BPM, key and energy as tag proposals ([#209](https://github.com/BradHudsonGrant/RESONANCE/issues/209)). Evidence: merged in [#217](https://github.com/BradHudsonGrant/RESONANCE/pull/217); `crates/core/src/analysis_tags.rs` proposes the BPM of the effective grid (whole when constant to 0.01 BPM, else one decimal), the key in the Settings notation and, when a field is chosen, the energy level, never over a field the user holds; analysis and online proposals replace only their own; `crates/library/tests/analysis_tags.rs` accepts BPM and key on a generated FLAC, reads back `124` and `8A`, and undo restores the old key; migration 0033 lets the BPM and Key columns show, sort and filter on the analysed value as an estimate, which `ui/e2e/library.e2e.ts` checks on a track with no tags.
- [x] Benchmarks ([#222](https://github.com/BradHudsonGrant/RESONANCE/issues/222)). Evidence: merged in [#224](https://github.com/BradHudsonGrant/RESONANCE/pull/224); the end-of-M5 analysis numbers are in [analysis.md](benchmarks/analysis.md) and every budget is met at v0.6.0 in [budgets-v0.6.0.md](benchmarks/budgets-v0.6.0.md), idle memory 141 MB private working set.

Accept:

- [x] Grid and key accuracy reported against references on the local fixtures. Evidence: [#224](https://github.com/BradHudsonGrant/RESONANCE/pull/224); against the files' own tags, beat-grid tempo matched all 9 BPM tags within 0.5 BPM, and key matched 10 of 24 exactly with a MIREX weighted score of 0.575 ([analysis.md](benchmarks/analysis.md)). No downbeat references exist on the fixtures. Raising key accuracy is [#223](https://github.com/BradHudsonGrant/RESONANCE/issues/223).
- [x] Analysis throughput and VRAM recorded. Evidence: [#224](https://github.com/BradHudsonGrant/RESONANCE/pull/224); 47 recordings (4.3 hours) in 602 s on the CPU, 26 times faster than real time, 4.7 cores busy, 2.27 GB peak working set and no GPU memory, since CUDA and TensorRT need the CUDA 13 libraries, which are not installed ([analysis.md](benchmarks/analysis.md)). The GPU run is [#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212).
- [x] Corrections survive re-analysis. Evidence: `corrections_survive_a_new_analysis_until_reset` in `crates/api/src/beat_grid.rs` keeps a doubled, re-barred and warped grid after a new analyser run finds 90 BPM, until the user resets it ([#198](https://github.com/BradHudsonGrant/RESONANCE/pull/198)).

## M6 Flow and discovery, v0.7.0

[Milestone on GitHub](https://github.com/BradHudsonGrant/RESONANCE/milestone/6)

The app is reshaped before Discovery is built into it: one Library with Tag and Analyse modes, Ready as the one status, playlists for every list, a tabbed inspector and an activity line ([ADR 0036](adr/0036-one-library-with-modes.md), [journey.md](design/journey.md)). The work runs in three steps, in order.

First, the bugs and the measure:

- [x] Design for the overhaul ([#232](https://github.com/BradHudsonGrant/RESONANCE/issues/232)). Evidence: merged in [#264](https://github.com/BradHudsonGrant/RESONANCE/pull/264); ADR 0036 and `docs/design/journey.md`.
- [x] The grid editor draws the analysed waveform ([#233](https://github.com/BradHudsonGrant/RESONANCE/issues/233)). Evidence: merged in [#265](https://github.com/BradHudsonGrant/RESONANCE/pull/265); the editor reads the grid again when analysis finishes, a failed waveform says why under the lane, `grid-editor.test.ts` and `local_socket.rs` cover both
- [x] Saving suggestions in Prep works ([#234](https://github.com/BradHudsonGrant/RESONANCE/issues/234)). Evidence: merged in [#278](https://github.com/BradHudsonGrant/RESONANCE/pull/278); a save to a 15 MB MP3 takes 3 s instead of 13 s in the development core and says what it is doing, `prep.test.ts` covers a slow, a refused and a background-refresh save
- [ ] Select all and Shift ranges tick every track ([#266](https://github.com/BradHudsonGrant/RESONANCE/issues/266))
- [ ] An empty batch edit changes nothing ([#267](https://github.com/BradHudsonGrant/RESONANCE/issues/267)). An empty value is refused and clearing is its own choice since [#279](https://github.com/BradHudsonGrant/RESONANCE/pull/279); undoing a batch edit waits for [#258](https://github.com/BradHudsonGrant/RESONANCE/issues/258)
- [ ] A timed task script, run once on the current build ([#262](https://github.com/BradHudsonGrant/RESONANCE/issues/262))

Then the fixes that need no new structure:

- [ ] One plain name for each action ([#235](https://github.com/BradHudsonGrant/RESONANCE/issues/235))
- [ ] Sheets and popovers close on a click outside ([#236](https://github.com/BradHudsonGrant/RESONANCE/issues/236))
- [ ] The app's own context menus everywhere ([#237](https://github.com/BradHudsonGrant/RESONANCE/issues/237))
- [ ] Artwork on by default, no Status or # column ([#238](https://github.com/BradHudsonGrant/RESONANCE/issues/238)), and fit columns ([#239](https://github.com/BradHudsonGrant/RESONANCE/issues/239))
- [ ] The A to B dock leaves Library ([#240](https://github.com/BradHudsonGrant/RESONANCE/issues/240))
- [ ] The activity line ([#241](https://github.com/BradHudsonGrant/RESONANCE/issues/241))
- [ ] Spaces that aren't built yet are hidden ([#261](https://github.com/BradHudsonGrant/RESONANCE/issues/261))
- [ ] The keyboard shortcuts sheet ([#253](https://github.com/BradHudsonGrant/RESONANCE/issues/253))
- [ ] The selected track stays when the sort or search changes ([#268](https://github.com/BradHudsonGrant/RESONANCE/issues/268)), and the keyboard goes from search to the table and back between spaces ([#269](https://github.com/BradHudsonGrant/RESONANCE/issues/269))
- [ ] Tooltips wait, close and describe their control ([#271](https://github.com/BradHudsonGrant/RESONANCE/issues/271))
- [ ] High contrast, the focus ring and player errors can be read ([#272](https://github.com/BradHudsonGrant/RESONANCE/issues/272))
- [ ] Bigger click areas in the table ([#273](https://github.com/BradHudsonGrant/RESONANCE/issues/273))
- [ ] The app opens the way it was left ([#274](https://github.com/BradHudsonGrant/RESONANCE/issues/274))

Then the structure, starting with a browser prototype of the modes tried on the task script:

- [ ] Ready, the one status a track has ([#252](https://github.com/BradHudsonGrant/RESONANCE/issues/252))
- [ ] The inspector's header and tabs ([#242](https://github.com/BradHudsonGrant/RESONANCE/issues/242)), and resizing it ([#243](https://github.com/BradHudsonGrant/RESONANCE/issues/243))
- [ ] Tag and Analyse modes ([#244](https://github.com/BradHudsonGrant/RESONANCE/issues/244)), Tag mode in place of Prep ([#245](https://github.com/BradHudsonGrant/RESONANCE/issues/245)) and the Tags tab in working order ([#246](https://github.com/BradHudsonGrant/RESONANCE/issues/246))
- [ ] A home for duplicates and missing files ([#257](https://github.com/BradHudsonGrant/RESONANCE/issues/257))
- [ ] One rule for writing changes into files ([#258](https://github.com/BradHudsonGrant/RESONANCE/issues/258))
- [ ] Playlists in place of collections and smart views ([#247](https://github.com/BradHudsonGrant/RESONANCE/issues/247)), with folders ([#259](https://github.com/BradHudsonGrant/RESONANCE/issues/259))
- [ ] Undo for playlist edits ([#270](https://github.com/BradHudsonGrant/RESONANCE/issues/270))
- [ ] Rating and colour in place of the favourite star ([#256](https://github.com/BradHudsonGrant/RESONANCE/issues/256))
- [ ] Three spaces, with the library and playlists in the sidebar ([#248](https://github.com/BradHudsonGrant/RESONANCE/issues/248))
- [ ] Settings as a page with sections and search ([#249](https://github.com/BradHudsonGrant/RESONANCE/issues/249))
- [ ] Interface size ([#275](https://github.com/BradHudsonGrant/RESONANCE/issues/275))
- [ ] The search box says what it does ([#250](https://github.com/BradHudsonGrant/RESONANCE/issues/250))
- [ ] Analysis takes the tracks in view first ([#260](https://github.com/BradHudsonGrant/RESONANCE/issues/260))
- [ ] First run from an empty library to tracks ready to play ([#251](https://github.com/BradHudsonGrant/RESONANCE/issues/251))

Discovery, built into the new layout:

- [ ] Embeddings and "similar" ([#225](https://github.com/BradHudsonGrant/RESONANCE/issues/225))
- [ ] Matches in the inspector ([#226](https://github.com/BradHudsonGrant/RESONANCE/issues/226))
- [ ] Smart playlists and suggested playlists ([#227](https://github.com/BradHudsonGrant/RESONANCE/issues/227))
- [ ] Natural-language search with editable chips ([#228](https://github.com/BradHudsonGrant/RESONANCE/issues/228))
- [ ] Analyse selected tracks, all unanalysed tracks, or new tracks after a scan ([#229](https://github.com/BradHudsonGrant/RESONANCE/issues/229))

Carried from M5 and earlier:

- [ ] Keep the app responsive while a track analyses ([#205](https://github.com/BradHudsonGrant/RESONANCE/issues/205))
- [ ] Run analysis on the best GPU target each machine can load ([#212](https://github.com/BradHudsonGrant/RESONANCE/issues/212))
- [ ] Raise key accuracy on dance music ([#223](https://github.com/BradHudsonGrant/RESONANCE/issues/223))
- [ ] Hold the table's refresh rate at 2560 by 1440 with many columns ([#136](https://github.com/BradHudsonGrant/RESONANCE/issues/136)) and with the Waveform column ([#187](https://github.com/BradHudsonGrant/RESONANCE/issues/187))
- [ ] Find untagged versions through a fingerprint index ([#166](https://github.com/BradHudsonGrant/RESONANCE/issues/166))

Accept:

- [ ] The task script ([#262](https://github.com/BradHudsonGrant/RESONANCE/issues/262)) run again at the end of the milestone: every task is finished faster than on the first run, and none needs help.
- [ ] Every action that starts work shows its result in the activity line without opening anything.
- [ ] Across twenty real searches from everyday use, the understood query is right or fixable in one edit.
- [ ] Search over the full library returns in under a second.

## M7 Decks, v0.8.0

- [ ] The audio engine, two decks and mixer
- [ ] The action layer
- [ ] Keyboard and mouse
- [ ] Gamepad with an on-screen layout
- [ ] MIDI learn
- [ ] A first Rane System One mapping: transport, cues, faders and EQ, with the platters as far as their messages can be decoded
- [ ] Recording with control log
- [ ] The Next panel
- [ ] The library under the decks, and Mix this playlist ([#254](https://github.com/BradHudsonGrant/RESONANCE/issues/254))
- [ ] Import playlists from rekordbox, Serato and Engine DJ, read only, brought forward from M11 ([#263](https://github.com/BradHudsonGrant/RESONANCE/issues/263))
- [ ] Blend preview from the Library row menu ([#255](https://github.com/BradHudsonGrant/RESONANCE/issues/255))

Accept:

- [ ] An hour of playback with no dropouts at the chosen buffer size.
- [ ] Latency measured.
- [ ] A full mix can be played from the keyboard alone and from a gamepad alone.
- [ ] A session records and plays back.

## M8 Coach, v0.9.0

- [ ] Live measurements
- [ ] The guidance engine
- [ ] The coach strip
- [ ] Transition cards
- [ ] Session summaries

Accept:

- [ ] On synthetic pairs with known offsets, level differences and key clashes, the coach reports each within tolerance and gives the right prompt.
- [ ] With Coach off there is no measurable cost.

## M9 Replay, v0.10.0

- [ ] Analysis of Resonance sessions
- [ ] Analysis of imported recordings
- [ ] Timeline and notes
- [ ] Practise this transition
- [ ] Progress

Accept:

- [ ] On a mix rendered from known tracks with known errors, Replay finds the transitions and the errors.
- [ ] Exact and estimated figures are labelled.

## M10 Sets and transitions, v0.11.0

A set is a playlist shown on a timeline ([ADR 0036](adr/0036-one-library-with-modes.md)), so this milestone adds views and generation to playlists, not a new kind of list.

- [ ] The set timeline with real durations
- [ ] Suggestions with reasons
- [ ] Transition previews
- [ ] Generation with alternatives

Accept:

- [ ] A generated 90-minute set's stated length is within a minute of its rendered length.

## M11 Other libraries and Organise, v0.12.0

- [ ] rekordbox adapter, read then write
- [ ] Engine DJ adapter, read then write
- [ ] Export
- [ ] Organise with plans, undo and library updates

Accept:

- [ ] Round trips on sandbox copies lose nothing.
- [ ] Every write is backed up and verified.

## M12 Stems and more hardware, v0.13.0

- [ ] Stems on demand
- [ ] Stem controls on the decks
- [ ] More controller mappings, starting with the DDJ-FLX4
- [ ] A first macOS or Linux build on a bundled-Chromium runtime

## 1.0

- [ ] Whatever the earlier milestones left open
- [ ] The v3 clean-up: list every file and folder v3 created (the app folder, its AppData folders, its quarantine folders under `D:\Music`), review the list with sizes, and send what is approved to the Recycle Bin. [v3-notes.md](v3-notes.md) has the starting inventory.

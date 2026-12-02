# 0034: Beat grid editor

Date: 2 December 2026. Status: accepted.

## Context

A beat tracker gets some tracks wrong: half or double the tempo, bar 1 on beat 3, or a grid that slides off a vinyl rip whose speed drifts. The user needs to fix the grid quickly, hear that it is right, and know that the next analysis will not undo the fix. Corrections already have their own table, `beat_grid_user`, keyed by track and holding every beat in track time. The editor sits in the Inspector, next to a waveform and a preview that both run in the time of the track's file, not track time.

## Decision

- The corrections are rules in `crates/core/src/grid_edit.rs`: shift, halve, double, set downbeat, tap tempo and warp markers. Each takes the grid the track shows and returns a whole new grid, extended to cover the track at the tempo of its end beats. The result goes into `beat_grid_user`, which analysis never writes, so the user's grid wins until they choose the analysed one again.
- Tap tempo takes the median gap between taps after dropping gaps more than 20% from the first median, so a missed or doubled tap does not move it. It needs 4 taps. The grid sits where the taps fall on average and keeps each beat's place in the bar.
- A warp marker is a beat where the spacing changes. Adding one moves the nearest beat to the playhead; the beats back to the marker before it are spaced evenly, and the rest of the track moves with it. Moving a marker respaces the beats between its neighbours only. Markers are not stored on their own, because a grid of evenly spaced stretches already carries them, so the schema does not change.
- The editor works in the file's time. The API moves times between file and track time with the file's alignment, so a replaced file with a different start still lines up.
- The metronome is in the engine's preview channel. Both clicks are made once per output rate into fixed arrays, a 1.6 kHz downbeat over 12 ms and a 1 kHz beat over 10 ms, and the beats arrive as one boxed list made off the audio thread and handed back to be freed elsewhere. The callback places each click on its beat's sample and allocates nothing.
- The whole waveform for the editor comes from `GET /waveforms?track=<id>`, and the `waveforms` scheme on the desktop, in the same frame the decks use. It is decoded when the editor asks for it and not stored.

## What would change it

Users wanting markers that do not bend the grid, such as a pinned beat that only marks a place, would need markers stored apart from the beats. Phrase bands and cue markers on the editor's waveform follow once phrases and cues are in the Inspector.

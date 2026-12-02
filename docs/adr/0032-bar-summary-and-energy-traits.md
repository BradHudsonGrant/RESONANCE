# 0032: Bar summary, energy and traits

Date: 2 December 2026. Status: accepted.

## Context

Transition scoring, phrase detection and the coach need to know what happens in each bar, not just a track's BPM, key and loudness. A frame-level spectrogram is far too big to keep for 100,000 tracks. `docs/transition-analysis.md` sets out a fixed 48-byte summary per bar as the middle ground. The inspector also needs an energy curve and five traits (danceability, energy, warmth, vocal presence, groove), and nothing measured them yet. Vocal detection could use a model or stems, but stems are Tier 3 and a small vocal classifier would need its own licence check and false-positive tests on synth leads.

## Decision

- `BarSummary` lives in `crates/core/src/bar_summary.rs`: `#[repr(C)]`, asserted at 48 bytes, and written field by field in little-endian order rather than transmuted, so a stored summary reads the same on any machine. A track's bars are packed back to back into `bar_features_auto`, 9,216 bytes for 192 bars.
- Bars follow the downbeat grid. Only whole 4/4 bars from bar 1 on are summarised; the pickup and the part-bar at the end are left out.
- Features that need finer timing than a 46 ms window come from a pass at the file's own rate through Linkwitz-Riley filters, summed in 1 ms blocks: kick crest and decay, sub-bass duty (30 to 150 Hz held within 12 dB of the bar's peak), hat onsets for swing, and the side channel. The rest comes from the shared front end's spectrum and its harmonic and percussive parts.
- Swing is the median phase of the off-beat sixteenths in each bar, with those near a quarter and three quarters of the beat folded together (Peeters). A bar with fewer than two reads straight.
- Drum steps are levels 0 to 3 against each band's 95th-percentile hit across the track. LHL syncopation reads the kick and snare bands only, because a sixteenth hat line fills every step.
- Vocal presence is plain DSP on the harmonic part of the mid channel from 250 Hz to 4 kHz: a pitch from 110 to 880 Hz held over 120 ms scores 0.4, vibrato at 4.5 to 7.5 Hz lifts it towards 1, and a weak formant band against the low end halves it. No model is shipped for it.
- Tension averages four parts: the spectral centroid rising over four bars, the low end dropping under a full top end, more hits than the bar before, and the dissonance of the bar's chroma.
- The energy curve, track energy, the other four traits and the mastering crest factor are rules in `crates/core` over the bars, stored in `energy_auto` with the grid's confidence. Schema v29 makes `energy_auto` again with those columns, since nothing had written to it.
- Novelty, section role and section confidence stay empty (role byte 255) until phrase detection fills them.

## What would change it

A vocal classifier under 2 MB with a permissive licence that beats this detector on synth leads in the local fixtures, or traits that disagree with how the library's tracks sound once they are shown in the inspector.

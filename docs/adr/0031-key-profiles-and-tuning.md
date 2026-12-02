# 0031: Key profiles and tuning

Date: 2 December 2026. Status: accepted.

## Context

Key detection scores a track's chroma against a major and a minor profile. Most minor club tracks use the natural minor, with a strong flat seventh. Profiles built for classical music lean on the raised seventh of the harmonic minor, so they read many of these tracks as their relative major. The profiles tuned for dance music are published inside GPL and AGPL code, which ADR 0005 rules out. Records also sit away from A4 = 440 Hz: vinyl rips, analogue masters and tracks recorded off pitch can be up to a quarter-tone out, and a chroma that ignores that splits each note across two pitch classes.

## Decision

- The profiles are our own, in `crates/analysis/src/key.rs`: tonic, fifth and third highest, the other scale notes in the middle, and notes outside the scale low. The minor profile is the natural minor, with the flat seventh above the raised seventh. Candidates are scored by Pearson correlation over all 24 keys.
- Tuning comes first. Peaks on the harmonic spectrum from 100 Hz to 2 kHz are placed between bins by a parabola through their magnitudes raised to 0.2308, which fits a Hann window's main lobe. Each peak's distance from the nearest semitone is a point on a circle 100 cents round, and the circular mean of those points, with louder peaks counting more, is the offset in -50 to +50 cents.
- The chroma reads peaks from 200 Hz to 5 kHz, moved by that offset. Only stretches where the harmonic part carries at least a quarter of the energy in that band count, so a drum intro does not pull the key. A stretch is a bar when a beat grid exists and 2 seconds when it does not.
- Confidence is the best fit times its lead over the runner-up, with a lead of 0.1 counting as certain.
- The estimate is stored in `key_auto` by audio hash. The user's key stays in the key tag's user layer (ADR 0018) and always wins.
- The maths the coach needs lives in `crates/core/src/harmony.rs`: the pitch offset of a deck with keylock on or off, the quarter-tone clash check, semitone transposition, and Bernardes' tonal interval vectors for how related two chords are and how dissonant they are together.

## What would change it

Key accuracy against the references on the local fixtures, measured at the end of M5, falling short of rekordbox's, or a permissively licensed set of dance-music profiles appearing.

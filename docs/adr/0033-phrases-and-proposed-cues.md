# 0033: Phrases and proposed cues

Date: 2 December 2026. Status: accepted.

## Context

DJs mix by phrase: intro, buildup, drop, breakdown, cooldown and outro. They set cues where they make a decision, not on verse and chorus labels. In techno and progressive a new part often comes in at the same loudness, so a boundary finder that reads energy alone misses it. `docs/transition-analysis.md` asks for checkerboard novelty on four bar channels, a dynamic programme with 8, 16 and 32-bar priors, and a set of proposed cues kept apart from the user's own. Neural structure models such as `allin1` are trained on pop and need stems or a GPU, so they stay out of the Rust workspace.

## Decision

- The rules live in `crates/core/src/phrase.rs` and read only the 48-byte bar summaries. `crates/analysis/src/phrases.rs` places the cues in seconds and moves each one to the upward zero-crossing of the summed channels within 0.5 ms of its downbeat.
- Novelty is Foote's checkerboard kernel at 8 and 16 bars wide over four similarity matrices: the low end under 150 Hz (level against the loudest bars and sub-bass duty), harmony as a Bernardes tonal interval vector, the 48-step drum grid, and vocal activity. Harmony counts only in bars at least a quarter harmonic, because a drum bar's chroma is hat noise.
- One semi-Markov programme splits the bars and names the phrases together. Phrases of 8, 16 and 32 bars cost nothing, 4, 24, 48 and 64 a little, other multiples of 4 more and the rest most. Boundaries gain from novelty peaks and from two anchors: the first bar of the first drop, where the low end and kick stay full for 4 bars, and the bar after the last kick. Boundaries off the 4-bar grid counted from that drop cost more. The order of roles follows club tracks: a buildup leads only into a drop, and a breakdown or cooldown only follows one.
- A phrase's confidence is how much better its role fits than the best other role its neighbours allow, per bar, scaled to 0 to 1. Novelty, role and confidence are written into each bar's summary as well as into `phrase_auto`.
- Edge flags are plain rules: a cold vocal intro (vocal activity at least 0.5 in bar 1), a beatless intro or outro (no kick in the first or last bar), and a sustained bass outro (sub-bass duty at least 0.6 across the last 4 bars with the low end still up). They are stored in `phrase_edges_auto`.
- Proposed cues are Mix-in at bar 1, Groove / Bass in where the low end first comes within 3 dB of the drops' median (left out when that is Drop 1), Buildup, Drop 1, Drop 2, Breakdown, and Mix-out 16 bars before the outro or 32 bars before the end when there is none. When the outro is under 16 bars or the track ends cold, an 8-bar clean drum loop is proposed, or a 4-bar one if no 8 fits: at least 55% percussive, vocal under 0.2, a kick, and first and last bars alike enough on drums, harmony and low end to repeat without a seam.
- Proposals go in `cue_proposed` by audio hash, in the time of the decoded audio, and are shown in track time. Schema v30 makes the table again with an end time that only a loop has. A new analysis replaces every proposal. Accepting one copies it into the user's `cue` table, which analysis never writes to, and a proposal within 5 ms of a user's cue is not shown.

## What would change it

Phrase boundaries that miss on the local fixtures more often than they hit, or a permissively licensed structure model small enough to run on the CPU that beats these rules on club tracks.

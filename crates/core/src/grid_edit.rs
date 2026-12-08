//! The grid editor's corrections. Each one takes the grid the track shows and returns the grid
//! the user meant, which is stored as the track's own grid and wins over every later analysis.
//!
//! A drifting grid, as on a vinyl rip, is edited with warp markers: beats pinned in place, with
//! the beats between two of them spaced evenly. Markers are not stored on their own. A marker is
//! a beat where the spacing changes, so a grid of evenly spaced stretches carries its markers in
//! its beats, and an unedited constant grid has none.

use crate::analysis::BeatGrid;
use crate::beat_grid::{BEATS_PER_BAR, fit_tempo};

/// The slowest and fastest tempos the editor makes a grid at.
pub const LOWEST_BPM: f64 = 40.0;
pub const HIGHEST_BPM: f64 = 250.0;
/// Taps needed before a tempo counts: three gaps, so one stray tap can be outvoted.
pub const FEWEST_TAPS: usize = 4;
/// A gap between taps further than this from the median gap is a missed or doubled tap.
const TAP_OUTLIER: f64 = 0.2;
/// Spacing that changes by more than this between two beats marks a warp marker. Beats placed by
/// the editor are exact to far below it; beats a person can hear apart are far above it.
const WARP_TOLERANCE_S: f64 = 1e-5;

/// Halving or doubling the tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoFactor {
    Half,
    Double,
}

/// One correction. Times are in track seconds.
#[derive(Debug, Clone, PartialEq)]
pub enum GridEdit {
    /// Keeps the grid as it is, as the user's own, because they checked it and it is right.
    Confirm,
    /// Moves every beat by the same amount; positive is later.
    Shift {
        delta_ms: f64,
    },
    ScaleTempo {
        factor: TempoFactor,
    },
    /// Makes the beat nearest `at_s` beat 1 of its bar, and renumbers the bars around it.
    SetDownbeat {
        at_s: f64,
    },
    /// Builds a constant grid from tapped beats: the tempo from their gaps, the phase from where
    /// they fell. On an existing grid the beats keep their place in the bar.
    TapTempo {
        taps_s: Vec<f64>,
    },
    /// Moves the beat nearest `at_s` to `at_s` and pins it there.
    AddWarpMarker {
        at_s: f64,
    },
    /// Moves the pinned beat at index `beat` to `to_s`.
    MoveWarpMarker {
        beat: u32,
        to_s: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum GridEditError {
    NoGrid,
    TooFewTaps,
    TempoOutOfRange { bpm: f64 },
    NoSuchMarker { beat: u32 },
    MarkerOutOfOrder,
    TooFewBeats,
}

impl std::fmt::Display for GridEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGrid => write!(f, "The track has no beat grid yet. Tap along to make one."),
            Self::TooFewTaps => write!(f, "Tap at least {FEWEST_TAPS} beats."),
            Self::TempoOutOfRange { bpm } => write!(
                f,
                "{bpm:.2} BPM is outside {LOWEST_BPM} to {HIGHEST_BPM} BPM."
            ),
            Self::NoSuchMarker { beat } => write!(f, "Beat {beat} is not a warp marker."),
            Self::MarkerOutOfOrder => write!(
                f,
                "A warp marker has to stay between the markers either side of it."
            ),
            Self::TooFewBeats => write!(f, "The edit would leave fewer than 2 beats."),
        }
    }
}

impl std::error::Error for GridEditError {}

/// Applies `edit` to `grid`, the grid the track shows now, if it has one. The result covers the
/// track from 0 to `duration_s`, extended at either end at the tempo of the nearest beats.
pub fn apply(
    grid: Option<&BeatGrid>,
    edit: &GridEdit,
    duration_s: f64,
) -> Result<BeatGrid, GridEditError> {
    let grid = grid.filter(|grid| grid.beats_s.len() >= 2);
    if let GridEdit::TapTempo { taps_s } = edit {
        return tap_tempo(grid, taps_s, duration_s);
    }
    let grid = grid.ok_or(GridEditError::NoGrid)?;
    let downbeat = i64::from(grid.first_downbeat);
    let (beats, downbeat) = match *edit {
        GridEdit::Confirm => return Ok(grid.clone()),
        GridEdit::Shift { delta_ms } => {
            let delta = delta_ms / 1000.0;
            (
                grid.beats_s.iter().map(|beat| beat + delta).collect(),
                downbeat,
            )
        }
        GridEdit::ScaleTempo {
            factor: TempoFactor::Double,
        } => {
            let mut beats = Vec::with_capacity(grid.beats_s.len() * 2);
            for pair in grid.beats_s.windows(2) {
                beats.push(pair[0]);
                beats.push(0.5 * (pair[0] + pair[1]));
            }
            beats.extend(grid.beats_s.last());
            (beats, 2 * downbeat)
        }
        GridEdit::ScaleTempo {
            factor: TempoFactor::Half,
        } => {
            // Keep the beats on the same side of the bar as the downbeat, so it stays one.
            let parity = downbeat.rem_euclid(2) as usize;
            let beats: Vec<f64> = grid
                .beats_s
                .iter()
                .skip(parity)
                .step_by(2)
                .copied()
                .collect();
            (beats, (downbeat - parity as i64) / 2)
        }
        GridEdit::SetDownbeat { at_s } => {
            let nearest = nearest_beat(&grid.beats_s, at_s);
            (grid.beats_s.clone(), nearest as i64)
        }
        GridEdit::AddWarpMarker { at_s } => {
            let nearest = nearest_beat(&grid.beats_s, at_s);
            (warp(&grid.beats_s, nearest, at_s)?, downbeat)
        }
        GridEdit::MoveWarpMarker { beat, to_s } => {
            if !warp_markers(grid).contains(&beat) {
                return Err(GridEditError::NoSuchMarker { beat });
            }
            (warp(&grid.beats_s, beat as usize, to_s)?, downbeat)
        }
        GridEdit::TapTempo { .. } => return Err(GridEditError::NoGrid),
    };
    covering(beats, downbeat, duration_s)
}

/// The beats a warp marker pins: those where the spacing changes. The first and last beats are
/// the grid's ends rather than markers.
pub fn warp_markers(grid: &BeatGrid) -> Vec<u32> {
    let beats = &grid.beats_s;
    (1..beats.len().saturating_sub(1))
        .filter(|&index| {
            let before = beats[index] - beats[index - 1];
            let after = beats[index + 1] - beats[index];
            (after - before).abs() > WARP_TOLERANCE_S
        })
        .filter_map(|index| u32::try_from(index).ok())
        .collect()
}

/// The bar and the beat within it, both from 1, of beat `index`. Beats before bar 1 are the
/// pickup, bar 0.
pub fn bar_position(grid: &BeatGrid, index: usize) -> (i64, u8) {
    let from_downbeat = index as i64 - i64::from(grid.first_downbeat);
    let bar = from_downbeat.div_euclid(BEATS_PER_BAR as i64) + 1;
    let beat = from_downbeat.rem_euclid(BEATS_PER_BAR as i64) as u8 + 1;
    (bar.max(0), beat)
}

fn nearest_beat(beats: &[f64], at_s: f64) -> usize {
    let after = beats.partition_point(|beat| *beat < at_s);
    match (after.checked_sub(1), beats.get(after)) {
        (Some(before), Some(next)) if at_s - beats[before] <= next - at_s => before,
        (Some(before), None) => before,
        _ => after,
    }
}

/// Moves beat `index` to `to_s`. Beats back to the marker before it, or the first beat, are
/// spaced evenly up to it; beats up to the marker after it likewise. With no marker after it,
/// the rest of the grid moves with it and keeps its spacing.
fn warp(beats: &[f64], index: usize, to_s: f64) -> Result<Vec<f64>, GridEditError> {
    let markers: Vec<usize> = warp_markers(&BeatGrid {
        bpm: 1.0,
        beats_s: beats.to_vec(),
        first_downbeat: 0,
    })
    .into_iter()
    .map(|marker| marker as usize)
    .collect();
    let before = markers
        .iter()
        .rev()
        .copied()
        .find(|marker| *marker < index)
        .unwrap_or(0);
    let after = markers.iter().copied().find(|marker| *marker > index);
    if index == 0 || to_s <= beats[before] || after.is_some_and(|after| to_s >= beats[after]) {
        return Err(GridEditError::MarkerOutOfOrder);
    }
    let mut warped = beats.to_vec();
    let step = (to_s - beats[before]) / (index - before) as f64;
    for (offset, beat) in warped[before..=index].iter_mut().enumerate() {
        *beat = beats[before] + step * offset as f64;
    }
    match after {
        Some(after) => {
            let step = (beats[after] - to_s) / (after - index) as f64;
            for (offset, beat) in warped[index..=after].iter_mut().enumerate() {
                *beat = to_s + step * offset as f64;
            }
        }
        None => {
            let moved = to_s - beats[index];
            for beat in &mut warped[index + 1..] {
                *beat += moved;
            }
        }
    }
    Ok(warped)
}

fn tap_tempo(
    grid: Option<&BeatGrid>,
    taps_s: &[f64],
    duration_s: f64,
) -> Result<BeatGrid, GridEditError> {
    let mut taps = taps_s.to_vec();
    taps.sort_by(f64::total_cmp);
    if taps.len() < FEWEST_TAPS {
        return Err(GridEditError::TooFewTaps);
    }
    let gaps: Vec<f64> = taps.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let rough = median(&gaps);
    let kept: Vec<f64> = gaps
        .iter()
        .copied()
        .filter(|gap| (gap - rough).abs() <= TAP_OUTLIER * rough)
        .collect();
    let period = median(&kept);
    let bpm = 60.0 / period;
    if !(LOWEST_BPM..=HIGHEST_BPM).contains(&bpm) {
        return Err(GridEditError::TempoOutOfRange { bpm });
    }
    // Number each tap by the beats since the first, so a missed tap skips a number, and place
    // the grid where the taps fall on average.
    let anchor = taps
        .iter()
        .map(|tap| {
            let index = ((tap - taps[0]) / period).round();
            tap - index * period
        })
        .sum::<f64>()
        / taps.len() as f64;
    // Within the bar the first tap keeps the place its nearest beat had, or is beat 1 when the
    // track had no grid.
    let in_bar = grid
        .filter(|grid| !grid.beats_s.is_empty())
        .map(|grid| {
            let nearest = nearest_beat(&grid.beats_s, anchor);
            (nearest as i64 - i64::from(grid.first_downbeat)).rem_euclid(BEATS_PER_BAR as i64)
        })
        .unwrap_or(0);
    let beats = vec![anchor, anchor + period];
    covering(beats, -in_bar, duration_s)
}

/// Extends `beats` to cover 0 to `duration_s`, at the spacing of the beats at each end, and
/// trims any outside it. `downbeat` is the index of a beat that starts a bar, which may lie
/// outside the list; the result's first downbeat is the earliest one.
fn covering(beats: Vec<f64>, downbeat: i64, duration_s: f64) -> Result<BeatGrid, GridEditError> {
    if beats.len() < 2 {
        return Err(GridEditError::TooFewBeats);
    }
    let first_step = beats[1] - beats[0];
    let last_step = beats[beats.len() - 1] - beats[beats.len() - 2];
    if first_step <= 0.0 || last_step <= 0.0 {
        return Err(GridEditError::MarkerOutOfOrder);
    }
    let mut downbeat = downbeat;
    let mut front = Vec::new();
    let mut earlier = beats[0] - first_step;
    while earlier >= 0.0 {
        front.push(earlier);
        earlier -= first_step;
    }
    downbeat += front.len() as i64;
    front.reverse();
    let mut covered = front;
    covered.extend(beats);
    let end = duration_s.max(*covered.last().unwrap_or(&0.0));
    let mut later = covered[covered.len() - 1] + last_step;
    while later < end {
        covered.push(later);
        later += last_step;
    }
    let before_start = covered.partition_point(|beat| *beat < 0.0);
    covered.drain(..before_start);
    downbeat -= before_start as i64;
    if duration_s > 0.0 {
        covered.retain(|beat| *beat < duration_s);
    }
    if covered.len() < 2 {
        return Err(GridEditError::TooFewBeats);
    }
    let first_downbeat = downbeat.rem_euclid(BEATS_PER_BAR as i64) as u32;
    let bpm = fit_tempo(&covered, first_downbeat as usize, &[])
        .map(|fit| fit.bpm)
        .unwrap_or_else(|| 60.0 / first_step);
    if !(LOWEST_BPM..=HIGHEST_BPM).contains(&bpm) {
        return Err(GridEditError::TempoOutOfRange { bpm });
    }
    Ok(BeatGrid {
        bpm,
        beats_s: covered,
        first_downbeat,
    })
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        0.5 * (sorted[middle - 1] + sorted[middle])
    } else {
        sorted[middle]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DURATION: f64 = 60.0;

    fn constant(bpm: f64, first_s: f64, first_downbeat: u32) -> BeatGrid {
        let period = 60.0 / bpm;
        BeatGrid {
            bpm,
            beats_s: (0..)
                .map(|i| first_s + i as f64 * period)
                .take_while(|beat| *beat < DURATION)
                .collect(),
            first_downbeat,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_shift_moves_every_beat_and_fills_the_start() {
        let grid = constant(120.0, 0.1, 0);
        let shifted = apply(Some(&grid), &GridEdit::Shift { delta_ms: 450.0 }, DURATION).unwrap();
        // 0.55 s is the old first beat; one more beat fits in front of it at 0.05 s.
        assert!(close(shifted.beats_s[0], 0.05));
        assert!(close(shifted.beats_s[1], 0.55));
        // The old downbeat is now the second beat, so bar 1 starts there.
        assert_eq!(shifted.first_downbeat, 1);
        assert_eq!(shifted.bpm, 120.0);
        assert!(
            shifted
                .beats_s
                .iter()
                .all(|beat| (0.0..DURATION).contains(beat))
        );
    }

    #[test]
    fn confirming_keeps_the_grid_as_it_is() {
        let grid = constant(128.0, 0.1, 0);
        assert_eq!(apply(Some(&grid), &GridEdit::Confirm, DURATION), Ok(grid));
        assert_eq!(
            apply(None, &GridEdit::Confirm, DURATION),
            Err(GridEditError::NoGrid)
        );
    }

    #[test]
    fn doubling_and_halving_keep_the_downbeat_and_round_trip() {
        let grid = constant(64.0, 0.2, 0);
        let doubled = apply(
            Some(&grid),
            &GridEdit::ScaleTempo {
                factor: TempoFactor::Double,
            },
            DURATION,
        )
        .unwrap();
        assert_eq!(doubled.bpm, 128.0);
        let downbeat_s = grid.beats_s[0];
        let (bar, beat) = bar_position(
            &doubled,
            doubled
                .beats_s
                .iter()
                .position(|b| close(*b, downbeat_s))
                .unwrap(),
        );
        assert_eq!(beat, 1);
        assert!(bar >= 1);
        let halved = apply(
            Some(&doubled),
            &GridEdit::ScaleTempo {
                factor: TempoFactor::Half,
            },
            DURATION,
        )
        .unwrap();
        assert_eq!(halved.bpm, 64.0);
        assert_eq!(halved.first_downbeat, grid.first_downbeat);
        assert_eq!(halved.beats_s.len(), grid.beats_s.len());
        assert!(
            halved
                .beats_s
                .iter()
                .zip(&grid.beats_s)
                .all(|(a, b)| close(*a, *b))
        );
    }

    #[test]
    fn setting_the_downbeat_renumbers_the_bars() {
        let grid = constant(120.0, 0.0, 0);
        // Beat 6 sits at 3.0 s. A click just after it picks it.
        let set = apply(Some(&grid), &GridEdit::SetDownbeat { at_s: 3.1 }, DURATION).unwrap();
        assert_eq!(set.first_downbeat, 2);
        assert_eq!(bar_position(&set, 6), (2, 1));
        assert_eq!(bar_position(&set, 2), (1, 1));
        assert_eq!(bar_position(&set, 1), (0, 4));
        assert_eq!(set.beats_s, grid.beats_s);
    }

    #[test]
    fn tapping_ignores_a_missed_tap_and_a_stray_one() {
        // 125 BPM is 0.48 s a beat. One tap missed, one 60 ms early.
        let taps = [10.0, 10.48, 10.96, 11.92, 12.40, 12.82, 13.36, 13.84];
        let grid = apply(
            None,
            &GridEdit::TapTempo {
                taps_s: taps.to_vec(),
            },
            DURATION,
        )
        .unwrap();
        assert!((grid.bpm - 125.0).abs() < 0.3, "{}", grid.bpm);
        // A beat lands within 10 ms of the first tap, and with no grid before, it starts a bar.
        let nearest = nearest_beat(&grid.beats_s, 10.0);
        assert!((grid.beats_s[nearest] - 10.0).abs() < 0.01);
        assert_eq!(bar_position(&grid, nearest).1, 1);
    }

    #[test]
    fn tapping_keeps_each_beats_place_in_the_bar_and_refuses_too_few_taps() {
        let grid = constant(120.0, 0.0, 0);
        // Taps on beats 3, 4, 5 and 6, at 1.0 s to 2.5 s: the first is beat 3 of bar 1.
        let tapped = apply(
            Some(&grid),
            &GridEdit::TapTempo {
                taps_s: vec![1.0, 1.5, 2.0, 2.5],
            },
            DURATION,
        )
        .unwrap();
        let nearest = nearest_beat(&tapped.beats_s, 1.0);
        assert_eq!(bar_position(&tapped, nearest).1, 3);
        assert_eq!(
            apply(
                Some(&grid),
                &GridEdit::TapTempo {
                    taps_s: vec![1.0, 1.5]
                },
                DURATION
            ),
            Err(GridEditError::TooFewTaps)
        );
    }

    #[test]
    fn a_warp_marker_bends_a_drifting_grid_between_its_neighbours() {
        let grid = constant(120.0, 0.0, 0);
        assert!(warp_markers(&grid).is_empty());
        // The record ran slow: beat 40 is heard at 20.2 s, not 20.0 s.
        let warped = apply(
            Some(&grid),
            &GridEdit::AddWarpMarker { at_s: 20.2 },
            DURATION,
        )
        .unwrap();
        assert_eq!(warp_markers(&warped), vec![40]);
        assert!(close(warped.beats_s[40], 20.2));
        assert!(close(warped.beats_s[20], 10.1));
        // Past the marker the grid keeps its spacing, moved along.
        assert!(close(warped.beats_s[41] - warped.beats_s[40], 0.5));

        // A second marker further on; moving the first now bends only the stretch between.
        let twice = apply(
            Some(&warped),
            &GridEdit::AddWarpMarker { at_s: 40.3 },
            DURATION,
        )
        .unwrap();
        assert_eq!(warp_markers(&twice), vec![40, 80]);
        let moved = apply(
            Some(&twice),
            &GridEdit::MoveWarpMarker {
                beat: 40,
                to_s: 20.25,
            },
            DURATION,
        )
        .unwrap();
        assert_eq!(warp_markers(&moved), vec![40, 80]);
        assert!(close(moved.beats_s[40], 20.25));
        assert!(close(moved.beats_s[80], twice.beats_s[80]));
        assert!(close(moved.beats_s[100], twice.beats_s[100]));

        assert_eq!(
            apply(
                Some(&twice),
                &GridEdit::MoveWarpMarker {
                    beat: 40,
                    to_s: 41.0
                },
                DURATION
            ),
            Err(GridEditError::MarkerOutOfOrder)
        );
        assert_eq!(
            apply(
                Some(&twice),
                &GridEdit::MoveWarpMarker {
                    beat: 41,
                    to_s: 20.0
                },
                DURATION
            ),
            Err(GridEditError::NoSuchMarker { beat: 41 })
        );
    }

    #[test]
    fn an_edit_needs_a_grid_except_tapping() {
        assert_eq!(
            apply(None, &GridEdit::Shift { delta_ms: 5.0 }, DURATION),
            Err(GridEditError::NoGrid)
        );
    }
}

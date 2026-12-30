//! Between a place in a track and a count of beats, both ways, for a grid that may drift.
//!
//! Positions are in whatever unit the grid was given in: seconds for planning, source frames in
//! the engine. Past either end the grid carries on at the tempo it had there, so an intro with no
//! detected beats can still be counted and looped.

/// The spacing assumed for a grid with fewer than two beats, in the grid's own unit, is worthless,
/// so such a grid is refused.
const FEWEST_BEATS: usize = 2;
/// Beats the tempo at either end is averaged over.
const END_BEATS: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub struct BeatMap {
    beats: Box<[f64]>,
    first_downbeat: usize,
    period_before: f64,
    period_after: f64,
}

impl BeatMap {
    /// `None` when there are too few beats, or they do not run forwards.
    pub fn new(beats: Vec<f64>, first_downbeat: usize) -> Option<Self> {
        if beats.len() < FEWEST_BEATS || beats.windows(2).any(|pair| pair[1] <= pair[0]) {
            return None;
        }
        let last = beats.len() - 1;
        let span = END_BEATS.min(last);
        Some(Self {
            period_before: (beats[span] - beats[0]) / span as f64,
            period_after: (beats[last] - beats[last - span]) / span as f64,
            beats: beats.into_boxed_slice(),
            first_downbeat,
        })
    }

    /// The same grid with every position multiplied by `scale`, to change its unit.
    pub fn scaled(&self, scale: f64) -> Self {
        Self {
            beats: self.beats.iter().map(|beat| beat * scale).collect(),
            first_downbeat: self.first_downbeat,
            period_before: self.period_before * scale,
            period_after: self.period_after * scale,
        }
    }

    /// How many beats have passed at `position`, with the part of the current one after the
    /// point. Zero is the first beat of the grid, and before it the count is negative.
    pub fn beat_at(&self, position: f64) -> f64 {
        let last = self.beats.len() - 1;
        let after = self.beats.partition_point(|beat| *beat <= position);
        if after == 0 {
            (position - self.beats[0]) / self.period_before
        } else if after > last {
            last as f64 + (position - self.beats[last]) / self.period_after
        } else {
            let from = self.beats[after - 1];
            (after - 1) as f64 + (position - from) / (self.beats[after] - from)
        }
    }

    /// Where a beat count falls: the inverse of [`Self::beat_at`].
    pub fn position_of(&self, beat: f64) -> f64 {
        let last = self.beats.len() - 1;
        if beat <= 0.0 {
            self.beats[0] + beat * self.period_before
        } else if beat >= last as f64 {
            self.beats[last] + (beat - last as f64) * self.period_after
        } else {
            let whole = beat.floor();
            let index = whole as usize;
            self.beats[index] + (beat - whole) * (self.beats[index + 1] - self.beats[index])
        }
    }

    /// The length of the beat that `position` falls in.
    pub fn period_at(&self, position: f64) -> f64 {
        let last = self.beats.len() - 1;
        let after = self.beats.partition_point(|beat| *beat <= position);
        if after == 0 {
            self.period_before
        } else if after > last {
            self.period_after
        } else {
            self.beats[after] - self.beats[after - 1]
        }
    }

    /// The middle beat length, which a stray beat does not move.
    pub fn typical_period(&self) -> f64 {
        let mut periods: Vec<f64> = self
            .beats
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .collect();
        let middle = periods.len() / 2;
        *periods.select_nth_unstable_by(middle, f64::total_cmp).1
    }

    /// Beats since the last downbeat, from 0 up to 4.
    pub fn beat_in_bar(&self, beat: f64) -> f64 {
        (beat - self.first_downbeat as f64).rem_euclid(4.0)
    }

    /// The bar `beat` falls in, counted from the first downbeat.
    pub fn bar_of(&self, beat: f64) -> f64 {
        ((beat - self.first_downbeat as f64) / 4.0).floor()
    }

    /// The beat bar `bar` starts on.
    pub fn bar_start(&self, bar: f64) -> f64 {
        self.first_downbeat as f64 + 4.0 * bar
    }

    /// The nearest multiple of `step` beats, counted from the first downbeat.
    pub fn nearest_step(&self, beat: f64, step: f64) -> f64 {
        let from = self.first_downbeat as f64;
        from + ((beat - from) / step).round() * step
    }

    pub fn first_downbeat(&self) -> usize {
        self.first_downbeat
    }

    pub fn len(&self) -> usize {
        self.beats.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

/// How far `follower` is behind `leader` in beats, taken to the nearest beat, from -0.5 to 0.5.
pub fn phase_gap(leader: f64, follower: f64) -> f64 {
    let gap = leader - follower;
    gap - gap.round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady() -> BeatMap {
        BeatMap::new((0..64).map(|beat| 1.0 + 0.5 * f64::from(beat)).collect(), 2).unwrap()
    }

    #[test]
    fn a_place_and_its_beat_convert_both_ways_past_either_end() {
        let map = steady();
        for beat in [-7.25, 0.0, 3.5, 62.9, 63.0, 90.75] {
            assert!((map.beat_at(map.position_of(beat)) - beat).abs() < 1e-9);
        }
        assert!((map.beat_at(0.0) + 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_drifting_grid_is_followed_beat_by_beat() {
        let map = BeatMap::new(vec![0.0, 1.0, 1.9, 2.7], 0).unwrap();
        assert!((map.beat_at(1.45) - 1.5).abs() < 1e-9);
        assert!((map.period_at(1.95) - 0.8).abs() < 1e-9);
        assert!((map.typical_period() - 0.9).abs() < 1e-9);
    }

    #[test]
    fn bars_count_from_the_first_downbeat() {
        let map = steady();
        assert_eq!(map.beat_in_bar(2.0), 0.0);
        assert_eq!(map.beat_in_bar(1.0), 3.0);
        assert_eq!(map.bar_of(6.5), 1.0);
        assert_eq!(map.bar_start(1.0), 6.0);
        assert_eq!(map.nearest_step(4.4, 4.0), 6.0);
    }

    #[test]
    fn a_grid_that_runs_backwards_or_is_too_short_is_refused() {
        assert!(BeatMap::new(vec![1.0], 0).is_none());
        assert!(BeatMap::new(vec![1.0, 0.5, 2.0], 0).is_none());
    }

    #[test]
    fn the_phase_gap_is_the_short_way_round() {
        assert!((phase_gap(10.1, 7.0) - 0.1).abs() < 1e-9);
        assert!((phase_gap(10.0, 7.1) + 0.1).abs() < 1e-9);
        assert!((phase_gap(10.9, 7.0) + 0.1).abs() < 1e-9);
    }
}

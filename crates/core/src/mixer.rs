//! What a mixer's controls mean in decibels and hertz. The engine applies these to the audio, and
//! the coach and the transition planner read them backwards to say where a knob should sit.

/// Where the low band hands over to the mid. It is also where the analysis splits bass from
/// everything else, so a bass swap planned from the bar summaries is the one the EQ makes.
pub const LOW_CROSSOVER_HZ: f64 = 150.0;
pub const HIGH_CROSSOVER_HZ: f64 = 2_500.0;

/// How far a fully raised EQ knob lifts its band.
pub const EQ_BOOST_DB: f64 = 6.0;
/// An EQ or fader below this is as good as off.
pub const SILENT_DB: f64 = -60.0;
/// The loudness every deck is trimmed to, so two tracks start a blend level.
pub const TRIM_TARGET_LUFS: f64 = -11.0;
/// The most a trim adds or takes away.
pub const TRIM_RANGE_DB: f64 = 9.0;
/// Used when a track has no measured loudness: most club masters sit near -8 LUFS.
const UNMEASURED_TRIM_DB: f64 = -3.0;
/// A quiet master with full-scale peaks is lifted no further than this above full scale, which
/// the master limiter takes without being heard to work.
const MOST_PEAK_DBTP: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EqBand {
    Low,
    Mid,
    High,
}

impl EqBand {
    pub const ALL: [Self; 3] = [Self::Low, Self::Mid, Self::High];

    pub const fn index(self) -> usize {
        match self {
            Self::Low => 0,
            Self::Mid => 1,
            Self::High => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfaderCurve {
    /// Both decks at full level through the middle, then a smooth fall to the edge.
    #[default]
    Blend,
    /// Full level until the last few per cent of travel, for cutting and scratching.
    Cut,
}

pub fn decibels(gain: f64) -> f64 {
    20.0 * gain.max(1e-9).log10()
}

pub fn gain(decibels: f64) -> f64 {
    10f64.powf(decibels / 20.0)
}

/// The gain of an EQ knob at `position`, from 0 for a full kill through 0.5 for flat to 1 for
/// [`EQ_BOOST_DB`]. The lower half falls as a square, so a quarter turn is 12 dB down.
pub fn eq_gain(position: f64) -> f64 {
    let position = position.clamp(0.0, 1.0);
    if position <= 0.5 {
        (2.0 * position).powi(2)
    } else {
        gain((position - 0.5) * 2.0 * EQ_BOOST_DB)
    }
}

/// The knob position that gives `gain`: the inverse of [`eq_gain`].
pub fn eq_position(gain: f64) -> f64 {
    if gain <= 1.0 {
        0.5 * gain.max(0.0).sqrt()
    } else {
        (0.5 + decibels(gain) / (2.0 * EQ_BOOST_DB)).min(1.0)
    }
}

/// A channel fader's gain. A square law keeps the useful range in the upper half of the travel.
pub fn fader_gain(position: f64) -> f64 {
    position.clamp(0.0, 1.0).powi(2)
}

/// Each side's gain with the crossfader at `position`, from -1 for A alone to 1 for B alone.
pub fn crossfader_gains(position: f64, curve: CrossfaderCurve) -> [f64; 2] {
    let position = position.clamp(-1.0, 1.0);
    let away = |distance: f64| match curve {
        CrossfaderCurve::Blend => (distance.max(0.0) * std::f64::consts::FRAC_PI_2).cos(),
        CrossfaderCurve::Cut => ((1.0 - distance) / 0.06).clamp(0.0, 1.0),
    };
    [away(position), away(-position)]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterShape {
    Open,
    LowPass { cutoff_hz: f64 },
    HighPass { cutoff_hz: f64 },
}

/// The one-knob filter: turned left it closes a low-pass, turned right it opens a high-pass, and
/// in the middle it is out of the way.
pub fn filter_shape(position: f64) -> FilterShape {
    const DEAD_ZONE: f64 = 0.02;
    let position = position.clamp(-1.0, 1.0);
    let travel = (position.abs() - DEAD_ZONE) / (1.0 - DEAD_ZONE);
    if travel <= 0.0 {
        FilterShape::Open
    } else if position < 0.0 {
        FilterShape::LowPass {
            cutoff_hz: 20_000.0 * (60.0f64 / 20_000.0).powf(travel),
        }
    } else {
        FilterShape::HighPass {
            cutoff_hz: 20.0 * (6_000.0f64 / 20.0).powf(travel),
        }
    }
}

/// The trim that brings a track to [`TRIM_TARGET_LUFS`], without lifting its peaks past what the
/// limiter can hold quietly.
pub fn auto_trim_db(loudness_lufs: Option<f64>, true_peak_dbtp: Option<f64>) -> f64 {
    let Some(loudness) = loudness_lufs.filter(|loudness| loudness.is_finite()) else {
        return UNMEASURED_TRIM_DB;
    };
    let trim = (TRIM_TARGET_LUFS - loudness).clamp(-TRIM_RANGE_DB, TRIM_RANGE_DB);
    match true_peak_dbtp {
        Some(peak) if trim > 0.0 => trim.min((MOST_PEAK_DBTP - peak).max(0.0)),
        _ => trim,
    }
}

/// How far the tempo fader reaches either side of the track's own tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TempoRange {
    Six,
    #[default]
    Ten,
    Sixteen,
    Wide,
}

impl TempoRange {
    pub const ALL: [Self; 4] = [Self::Six, Self::Ten, Self::Sixteen, Self::Wide];

    pub const fn percent(self) -> u8 {
        match self {
            Self::Six => 6,
            Self::Ten => 10,
            Self::Sixteen => 16,
            Self::Wide => 50,
        }
    }
}

/// How many of the follower's beats to count as one of the leader's, so a 87 BPM track can ride
/// a 174 BPM one without being doubled in speed.
pub fn beat_multiple(leader_bpm: f64, follower_bpm: f64) -> f64 {
    [1.0, 0.5, 2.0]
        .into_iter()
        .min_by(|a, b| {
            let pull = |multiple: f64| (leader_bpm / (follower_bpm / multiple)).ln().abs();
            pull(*a).total_cmp(&pull(*b))
        })
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eq_knob_kills_at_the_bottom_and_is_flat_in_the_middle() {
        assert_eq!(eq_gain(0.0), 0.0);
        assert_eq!(eq_gain(0.5), 1.0);
        assert!((decibels(eq_gain(1.0)) - EQ_BOOST_DB).abs() < 1e-9);
        assert!((decibels(eq_gain(0.25)) + 12.04).abs() < 0.01);
    }

    #[test]
    fn a_position_and_its_gain_convert_both_ways() {
        for position in [0.0, 0.1, 0.3, 0.5, 0.7, 1.0] {
            assert!((eq_position(eq_gain(position)) - position).abs() < 1e-9);
        }
    }

    #[test]
    fn the_blend_curve_has_no_dip_in_the_middle_and_silences_the_far_side() {
        assert_eq!(crossfader_gains(0.0, CrossfaderCurve::Blend), [1.0, 1.0]);
        let [a, b] = crossfader_gains(1.0, CrossfaderCurve::Blend);
        assert!(a < 1e-9);
        assert_eq!(b, 1.0);
    }

    #[test]
    fn the_cut_curve_stays_open_until_the_edge() {
        let [a, _] = crossfader_gains(0.9, CrossfaderCurve::Cut);
        assert_eq!(a, 1.0);
        let [a, _] = crossfader_gains(1.0, CrossfaderCurve::Cut);
        assert_eq!(a, 0.0);
    }

    #[test]
    fn the_filter_is_open_in_the_middle_and_sweeps_either_way() {
        assert_eq!(filter_shape(0.0), FilterShape::Open);
        let FilterShape::LowPass { cutoff_hz } = filter_shape(-1.0) else {
            panic!("left is a low-pass");
        };
        assert!((cutoff_hz - 60.0).abs() < 1e-6);
        let FilterShape::HighPass { cutoff_hz } = filter_shape(1.0) else {
            panic!("right is a high-pass");
        };
        assert!((cutoff_hz - 6_000.0).abs() < 1e-6);
    }

    #[test]
    fn a_loud_master_is_trimmed_down_and_a_quiet_one_up_only_as_far_as_its_peaks_allow() {
        assert_eq!(auto_trim_db(Some(-7.0), Some(0.5)), -4.0);
        assert_eq!(auto_trim_db(Some(-15.0), Some(-6.0)), 4.0);
        assert_eq!(auto_trim_db(Some(-18.0), Some(0.0)), 3.0);
        assert_eq!(auto_trim_db(None, None), UNMEASURED_TRIM_DB);
    }

    #[test]
    fn half_time_tracks_count_every_other_beat() {
        assert_eq!(beat_multiple(174.0, 87.0), 0.5);
        assert_eq!(beat_multiple(87.0, 174.0), 2.0);
        assert_eq!(beat_multiple(126.0, 124.0), 1.0);
    }
}

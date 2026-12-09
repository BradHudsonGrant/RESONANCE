//! The stages one track goes through in an analysis job, how far through the job each puts it,
//! and what a track's place in the queue is.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnalysisStage {
    Decoding,
    Beats,
    Key,
    BarFeatures,
    Phrases,
}

impl AnalysisStage {
    /// The order a track runs through, each stage using what the one before found.
    pub const ORDER: [Self; 5] = [
        Self::Decoding,
        Self::Beats,
        Self::Key,
        Self::BarFeatures,
        Self::Phrases,
    ];

    /// The share of one track's analysis time the stage takes. The shares add up to 1.
    pub const fn weight(self) -> f64 {
        // From one 4.4-minute MP3 on a release build: decoding 0.2 s, then 9.8 s for the spectrum
        // all the later stages share and the beat model. Key, bar features and phrases each take
        // well under 0.1 s once the spectrum is read.
        match self {
            Self::Decoding => 0.02,
            Self::Beats => 0.95,
            Self::Key => 0.01,
            Self::BarFeatures => 0.01,
            Self::Phrases => 0.01,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Decoding => "Decoding",
            Self::Beats => "Finding beats",
            Self::Key => "Reading the key",
            Self::BarFeatures => "Measuring bars",
            Self::Phrases => "Finding phrases",
        }
    }

    /// The share of one track done once every stage before this one has finished.
    pub fn track_fraction_before(self) -> f64 {
        Self::ORDER
            .iter()
            .take_while(|stage| **stage != self)
            .map(|stage| stage.weight())
            .sum()
    }
}

/// A track a running analysis job is on, and the stage that track has reached. A job can be on
/// several tracks at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalysisStep {
    pub track_id: i64,
    pub stage: AnalysisStage,
}

/// What a running job reports: that it is about to take a track, that a track reached a stage,
/// or that a track is finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisUpdate {
    Between,
    Reached(AnalysisStep),
    Finished { track_id: i64 },
}

/// How much of a job is done, from 0 to 1, when `done` of `total` tracks have finished and the
/// tracks still in hand have reached `current`. It moves as each stage finishes, so a 1-track
/// job does not sit at nothing for its whole run.
pub fn job_fraction(done: u64, total: u64, current: &[AnalysisStage]) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let within: f64 = current
        .iter()
        .map(|stage| stage.track_fraction_before())
        .sum();
    ((done as f64 + within) / total as f64).clamp(0.0, 1.0)
}

/// Where a track stands with the analysis jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackAnalysisState {
    /// No job will analyse it.
    Idle,
    /// A job will reach it.
    Queued,
    Analysing(AnalysisStage),
}

/// One queued or running analysis job, as far as a single track is concerned.
#[derive(Debug, Clone, Copy)]
pub struct PendingAnalysis<'a> {
    /// The tracks it covers. Empty means every track.
    pub track_ids: &'a [i64],
    /// The tracks it is on, and where each is.
    pub steps: &'a [AnalysisStep],
}

/// A track a job is on is analysing. Otherwise one a job covers is queued, unless it is already
/// analysed, which is how a library-wide job passes over most tracks.
pub fn track_analysis_state(
    track_id: i64,
    analysed: bool,
    jobs: &[PendingAnalysis<'_>],
) -> TrackAnalysisState {
    if let Some(step) = jobs
        .iter()
        .flat_map(|job| job.steps)
        .find(|step| step.track_id == track_id)
    {
        return TrackAnalysisState::Analysing(step.stage);
    }
    let covered = jobs
        .iter()
        .any(|job| job.track_ids.is_empty() || job.track_ids.contains(&track_id));
    if covered && !analysed {
        TrackAnalysisState::Queued
    } else {
        TrackAnalysisState::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_add_up_to_one_track() {
        let total: f64 = AnalysisStage::ORDER
            .iter()
            .map(|stage| stage.weight())
            .sum();
        assert!((total - 1.0).abs() < 1e-9, "{total}");
        assert!(
            AnalysisStage::ORDER
                .iter()
                .all(|stage| stage.weight() > 0.0)
        );
    }

    #[test]
    fn the_beat_model_is_the_largest_stage() {
        let beats = AnalysisStage::Beats.weight();
        assert!(
            AnalysisStage::ORDER
                .iter()
                .all(|stage| stage.weight() <= beats)
        );
    }

    #[test]
    fn each_stage_starts_where_the_one_before_ends() {
        assert_eq!(AnalysisStage::Decoding.track_fraction_before(), 0.0);
        for pair in AnalysisStage::ORDER.windows(2) {
            let [before, after] = [pair[0], pair[1]];
            let expected = before.track_fraction_before() + before.weight();
            assert!((after.track_fraction_before() - expected).abs() < 1e-9);
        }
    }

    #[test]
    fn a_one_track_job_moves_as_each_stage_finishes() {
        let fractions: Vec<f64> = AnalysisStage::ORDER
            .iter()
            .map(|stage| job_fraction(0, 1, &[*stage]))
            .collect();
        assert_eq!(fractions[0], 0.0);
        assert!(fractions.windows(2).all(|pair| pair[1] > pair[0]));
        assert!(fractions[4] < 1.0);
        assert_eq!(job_fraction(1, 1, &[]), 1.0);
    }

    #[test]
    fn a_many_track_job_counts_whole_tracks_and_the_stage_of_each_in_hand() {
        let at_key = job_fraction(2, 4, &[AnalysisStage::Key]);
        let expected = (2.0 + AnalysisStage::Key.track_fraction_before()) / 4.0;
        assert!((at_key - expected).abs() < 1e-9);
        let two = job_fraction(2, 4, &[AnalysisStage::Key, AnalysisStage::Phrases]);
        let expected = (2.0
            + AnalysisStage::Key.track_fraction_before()
            + AnalysisStage::Phrases.track_fraction_before())
            / 4.0;
        assert!((two - expected).abs() < 1e-9);
        assert_eq!(job_fraction(0, 0, &[AnalysisStage::Beats]), 0.0);
        assert_eq!(job_fraction(9, 4, &[]), 1.0);
    }

    #[test]
    fn a_track_is_analysing_when_a_job_is_on_it() {
        let steps = [
            AnalysisStep {
                track_id: 2,
                stage: AnalysisStage::Key,
            },
            AnalysisStep {
                track_id: 4,
                stage: AnalysisStage::Beats,
            },
        ];
        let jobs = [PendingAnalysis {
            track_ids: &[1, 2, 4],
            steps: &steps,
        }];
        assert_eq!(
            track_analysis_state(2, false, &jobs),
            TrackAnalysisState::Analysing(AnalysisStage::Key)
        );
        assert_eq!(
            track_analysis_state(4, false, &jobs),
            TrackAnalysisState::Analysing(AnalysisStage::Beats)
        );
        assert_eq!(
            track_analysis_state(1, false, &jobs),
            TrackAnalysisState::Queued
        );
        assert_eq!(
            track_analysis_state(3, false, &jobs),
            TrackAnalysisState::Idle
        );
    }

    #[test]
    fn a_library_job_queues_only_tracks_not_yet_analysed() {
        let jobs = [PendingAnalysis {
            track_ids: &[],
            steps: &[],
        }];
        assert_eq!(
            track_analysis_state(7, false, &jobs),
            TrackAnalysisState::Queued
        );
        assert_eq!(
            track_analysis_state(7, true, &jobs),
            TrackAnalysisState::Idle
        );
        assert_eq!(
            track_analysis_state(7, false, &[]),
            TrackAnalysisState::Idle
        );
    }
}

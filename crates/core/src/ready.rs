//! Ready, the one status a track has: what it still needs before it can be played out, worst first.

use crate::analysis::AnalysisProvenance;
use crate::beat_grid::needs_grid_check;
use crate::library::TagField;
use crate::prep::PrepStage;

/// What a track still needs. The order is the order shown when several apply, worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReadyStatus {
    MissingFile,
    QualityProblem,
    NeedsTags,
    NeedsAnalysis,
    CheckGrid,
    Duplicate,
    Ready,
}

impl ReadyStatus {
    pub const ALL: [Self; 7] = [
        Self::MissingFile,
        Self::QualityProblem,
        Self::NeedsTags,
        Self::NeedsAnalysis,
        Self::CheckGrid,
        Self::Duplicate,
        Self::Ready,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::MissingFile => "missing_file",
            Self::QualityProblem => "quality_problem",
            Self::NeedsTags => "needs_tags",
            Self::NeedsAnalysis => "needs_analysis",
            Self::CheckGrid => "check_grid",
            Self::Duplicate => "duplicate",
            Self::Ready => "ready",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MissingFile => "Missing file",
            Self::QualityProblem => "Quality problem",
            Self::NeedsTags => "Needs tags",
            Self::NeedsAnalysis => "Needs analysis",
            Self::CheckGrid => "Check the grid",
            Self::Duplicate => "Duplicate",
            Self::Ready => "Ready",
        }
    }

    /// The place in the order, as the database keeps it so the column can sort.
    pub fn rank(self) -> u8 {
        self as u8
    }

    pub fn from_rank(rank: u8) -> Option<Self> {
        Self::ALL.get(usize::from(rank)).copied()
    }
}

/// Everything Ready is decided from, for one file of a track.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyFacts {
    pub missing_file: bool,
    /// The file has a flag that another copy would fix
    /// ([`crate::quality::QualityKind::spoils_the_file`]).
    pub quality_problem: bool,
    pub tags: PrepStage,
    /// The [`crate::prep::NOTICED_TAGS`] the track has no value for.
    pub missing_tags: Vec<TagField>,
    /// Every analyser has been through the recording.
    pub analysed: bool,
    /// Where the track's grid came from. `None` without a grid.
    pub grid: Option<AnalysisProvenance>,
    /// Another file in the library holds the same recording.
    pub duplicate: bool,
}

impl ReadyFacts {
    pub fn status(&self) -> ReadyStatus {
        if self.missing_file {
            ReadyStatus::MissingFile
        } else if self.quality_problem {
            ReadyStatus::QualityProblem
        } else if self.needs_tags() {
            ReadyStatus::NeedsTags
        } else if !self.analysed {
            ReadyStatus::NeedsAnalysis
        } else if self.grid.is_none_or(needs_grid_check) {
            ReadyStatus::CheckGrid
        } else if self.duplicate {
            ReadyStatus::Duplicate
        } else {
            ReadyStatus::Ready
        }
    }

    /// A track that came in fully tagged needs no look-up. After a look-up, a genre, label or year
    /// nobody could find doesn't hold the track back for good, but an artist and a title always do.
    fn needs_tags(&self) -> bool {
        match self.tags {
            PrepStage::Review => true,
            PrepStage::NotSearched => !self.missing_tags.is_empty(),
            PrepStage::NoMatch | PrepStage::Done => self
                .missing_tags
                .iter()
                .any(|tag| matches!(tag, TagField::Artist | TagField::Title)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> ReadyFacts {
        ReadyFacts {
            missing_file: false,
            quality_problem: false,
            tags: PrepStage::Done,
            missing_tags: Vec::new(),
            analysed: true,
            grid: Some(AnalysisProvenance::Estimated { confidence: 0.9 }),
            duplicate: false,
        }
    }

    #[test]
    fn a_track_that_needs_nothing_is_ready() {
        assert_eq!(ready().status(), ReadyStatus::Ready);
    }

    #[test]
    fn the_worst_problem_shows_until_it_is_fixed() {
        let mut facts = ReadyFacts {
            missing_file: true,
            quality_problem: true,
            tags: PrepStage::Review,
            missing_tags: Vec::new(),
            analysed: false,
            grid: None,
            duplicate: true,
        };
        assert_eq!(facts.status(), ReadyStatus::MissingFile);
        facts.missing_file = false;
        assert_eq!(facts.status(), ReadyStatus::QualityProblem);
        facts.quality_problem = false;
        assert_eq!(facts.status(), ReadyStatus::NeedsTags);
        facts.tags = PrepStage::Done;
        assert_eq!(facts.status(), ReadyStatus::NeedsAnalysis);
        facts.analysed = true;
        assert_eq!(facts.status(), ReadyStatus::CheckGrid);
        facts.grid = Some(AnalysisProvenance::ConfirmedByUser);
        assert_eq!(facts.status(), ReadyStatus::Duplicate);
        facts.duplicate = false;
        assert_eq!(facts.status(), ReadyStatus::Ready);
    }

    #[test]
    fn a_track_never_looked_up_needs_tags_only_where_it_lacks_one() {
        let tagged = ReadyFacts {
            tags: PrepStage::NotSearched,
            ..ready()
        };
        assert_eq!(tagged.status(), ReadyStatus::Ready);
        let no_label = ReadyFacts {
            missing_tags: vec![TagField::Label],
            ..tagged
        };
        assert_eq!(no_label.status(), ReadyStatus::NeedsTags);
    }

    #[test]
    fn after_a_look_up_only_an_artist_or_title_holds_a_track_back() {
        for tags in [PrepStage::NoMatch, PrepStage::Done] {
            let no_label = ReadyFacts {
                tags,
                missing_tags: vec![TagField::Genre, TagField::Label, TagField::Year],
                ..ready()
            };
            assert_eq!(no_label.status(), ReadyStatus::Ready);
            let no_artist = ReadyFacts {
                missing_tags: vec![TagField::Artist],
                ..no_label
            };
            assert_eq!(no_artist.status(), ReadyStatus::NeedsTags);
        }
    }

    #[test]
    fn an_unsure_grid_asks_for_a_check_until_the_user_confirms_it() {
        let unsure = ReadyFacts {
            grid: Some(AnalysisProvenance::Estimated { confidence: 0.5 }),
            ..ready()
        };
        assert_eq!(unsure.status(), ReadyStatus::CheckGrid);
        let confirmed = ReadyFacts {
            grid: Some(AnalysisProvenance::ConfirmedByUser),
            ..ready()
        };
        assert_eq!(confirmed.status(), ReadyStatus::Ready);
    }

    #[test]
    fn names_and_ranks_come_back() {
        for status in ReadyStatus::ALL {
            assert_eq!(ReadyStatus::from_name(status.name()), Some(status));
            assert_eq!(ReadyStatus::from_rank(status.rank()), Some(status));
        }
        assert_eq!(ReadyStatus::from_rank(7), None);
    }
}

//! The library's modes. The plain library is for finding and choosing tracks; Tag and Analyse
//! mode add a few columns after the user's own, offer pills on what the track still needs, one
//! action for the tracks in view, and open the inspector on the tab that does the work. Nothing
//! else changes with the mode.

use crate::columns::LibraryColumn;
use crate::search::FilterPill;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LibraryMode {
    #[default]
    Library,
    Tag,
    Analyse,
}

/// The one action a mode offers for the tracks in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModeAction {
    AddMusicFolder,
    LookUpTags,
    Analyse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InspectorTab {
    Overview,
    Tags,
    Analysis,
    File,
}

impl LibraryMode {
    pub const ALL: [Self; 3] = [Self::Library, Self::Tag, Self::Analyse];

    /// Its place, as the database keeps it.
    pub fn rank(self) -> u8 {
        self as u8
    }

    pub fn from_rank(rank: u8) -> Option<Self> {
        Self::ALL.get(usize::from(rank)).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::Tag => "Tag",
            Self::Analyse => "Analyse",
        }
    }

    /// The columns the mode puts after the user's own. One the user already shows stays where
    /// the user put it.
    pub fn columns(self) -> &'static [LibraryColumn] {
        match self {
            Self::Library => &[],
            Self::Tag => &[
                LibraryColumn::Genre,
                LibraryColumn::Label,
                LibraryColumn::Year,
            ],
            Self::Analyse => &[LibraryColumn::Energy, LibraryColumn::GridConfidence],
        }
    }

    /// The pills, All first. Favourites and Recent stay in the plain library until rating
    /// replaces the star and Recently added moves to the sidebar.
    pub fn pills(self) -> &'static [FilterPill] {
        match self {
            Self::Library => &[FilterPill::All, FilterPill::Favourites, FilterPill::Recent],
            Self::Tag => &[
                FilterPill::All,
                FilterPill::ToReview,
                FilterPill::NotLookedUp,
                FilterPill::NoMatch,
                FilterPill::TagsDone,
            ],
            Self::Analyse => &[
                FilterPill::All,
                FilterPill::Unanalysed,
                FilterPill::NeedsCheck,
                FilterPill::Analysed,
            ],
        }
    }

    /// The pill to keep after a switch to this mode: the one in use if the mode offers it, else
    /// All, so a filter the user can no longer see never hides tracks.
    pub fn keeps(self, pill: FilterPill) -> FilterPill {
        if self.pills().contains(&pill) {
            pill
        } else {
            FilterPill::All
        }
    }

    pub fn action(self) -> ModeAction {
        match self {
            Self::Library => ModeAction::AddMusicFolder,
            Self::Tag => ModeAction::LookUpTags,
            Self::Analyse => ModeAction::Analyse,
        }
    }

    /// The tracks in view the action works on, counted on its button. The plain library's
    /// action is not about the tracks in view.
    pub fn action_pill(self) -> Option<FilterPill> {
        match self {
            Self::Library => None,
            Self::Tag => Some(FilterPill::NotLookedUp),
            Self::Analyse => Some(FilterPill::Unanalysed),
        }
    }

    pub fn inspector_tab(self) -> InspectorTab {
        match self {
            Self::Library => InspectorTab::Overview,
            Self::Tag => InspectorTab::Tags,
            Self::Analyse => InspectorTab::Analysis,
        }
    }

    /// A click on a mode's button: into it, or back to the library when it is the one in use.
    pub fn toggled(self, clicked: Self) -> Self {
        if self == clicked {
            Self::Library
        } else {
            clicked
        }
    }
}

impl ModeAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::AddMusicFolder => "Add music folder",
            Self::LookUpTags => "Look up tags",
            Self::Analyse => "Analyse",
        }
    }
}

impl FilterPill {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All tracks",
            Self::Favourites => "Favourites",
            Self::Recent => "Recent",
            Self::Analysed => "Analysed",
            Self::Unanalysed => "Unanalysed",
            Self::NeedsCheck => "Needs a check",
            Self::ToReview => "To review",
            Self::NotLookedUp => "Not looked up",
            Self::NoMatch => "No match",
            Self::TagsDone => "Done",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_mode_in_use_goes_back_to_the_library() {
        assert_eq!(
            LibraryMode::Library.toggled(LibraryMode::Tag),
            LibraryMode::Tag
        );
        assert_eq!(
            LibraryMode::Tag.toggled(LibraryMode::Analyse),
            LibraryMode::Analyse
        );
        assert_eq!(
            LibraryMode::Tag.toggled(LibraryMode::Tag),
            LibraryMode::Library
        );
    }

    #[test]
    fn every_mode_starts_its_pills_with_all_and_counts_one_of_them() {
        for mode in LibraryMode::ALL {
            assert_eq!(mode.pills().first(), Some(&FilterPill::All));
            if let Some(pill) = mode.action_pill() {
                assert!(mode.pills().contains(&pill), "{mode:?}");
            }
        }
    }

    #[test]
    fn a_pill_the_new_mode_lacks_goes_back_to_all() {
        assert_eq!(
            LibraryMode::Analyse.keeps(FilterPill::Unanalysed),
            FilterPill::Unanalysed
        );
        assert_eq!(
            LibraryMode::Tag.keeps(FilterPill::Unanalysed),
            FilterPill::All
        );
        assert_eq!(
            LibraryMode::Library.keeps(FilterPill::ToReview),
            FilterPill::All
        );
    }

    #[test]
    fn modes_keep_their_rank() {
        for mode in LibraryMode::ALL {
            assert_eq!(LibraryMode::from_rank(mode.rank()), Some(mode));
        }
        assert_eq!(LibraryMode::from_rank(3), None);
    }

    #[test]
    fn each_mode_opens_the_tab_that_does_its_work() {
        assert_eq!(LibraryMode::Library.inspector_tab(), InspectorTab::Overview);
        assert_eq!(LibraryMode::Tag.inspector_tab(), InspectorTab::Tags);
        assert_eq!(LibraryMode::Analyse.inspector_tab(), InspectorTab::Analysis);
    }
}

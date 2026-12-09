//! When a saved tag change goes into the file.

/// What Save does about the file. A change is never saved in the library alone while the file
/// could hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WriteRule {
    /// Write the file at once. Undo puts it back.
    #[default]
    Always,
    /// Show what would change in the file, and write it once the user agrees.
    Ask,
}

impl WriteRule {
    pub const ALL: [Self; 2] = [Self::Always, Self::Ask];

    /// Whether the user sees the changes before they are saved. A change no file can hold, such
    /// as a mix name, touches nothing on disk, so it never asks.
    pub const fn asks(self, files_to_change: usize) -> bool {
        matches!(self, Self::Ask) && files_to_change > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_writes_files_at_once_until_told_to_ask() {
        assert_eq!(WriteRule::default(), WriteRule::Always);
        assert!(!WriteRule::Always.asks(3));
        assert!(WriteRule::Ask.asks(1));
    }

    #[test]
    fn a_change_that_touches_no_file_never_asks() {
        for rule in WriteRule::ALL {
            assert!(!rule.asks(0));
        }
    }
}

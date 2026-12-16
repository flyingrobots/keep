//! This module owns the commit a witness says was checked.

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// The admitted lengths of a commit name: SHA-1 and SHA-256 in hexadecimal.
pub(super) const COMMIT_HEX_LENGTHS: [usize; 2] = [40, 64];

/// Whether the checked tree was exactly the named commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeState {
    /// The checked sources were the commit's, with nothing changed.
    Clean,
    /// The checked sources differed from the commit. The commit then names
    /// the base of what was checked and not what was checked.
    Modified,
}

impl TreeState {
    /// The words of the `tree` member.
    pub(super) const WORDS: [(Self, &'static str); 2] =
        [(Self::Clean, "clean"), (Self::Modified, "modified")];

    /// The word the `tree` member carries for this state.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Modified => "modified",
        }
    }
}

/// The commit a check ran against and whether the tree matched it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedCommit {
    commit: String,
    tree: TreeState,
}

impl CheckedCommit {
    /// Admits a full lowercase hexadecimal commit name and a tree state.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError::Text`] when `commit` is not 40 or 64
    /// lowercase hexadecimal digits.
    pub fn new(commit: &str, tree: TreeState) -> Result<Self, WitnessError> {
        let commit = witness_text::lower_hex(WitnessField::Commit, commit, &COMMIT_HEX_LENGTHS)?;
        Ok(Self { commit, tree })
    }

    /// The commit name in lowercase hexadecimal.
    #[must_use]
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// Whether the checked tree was exactly the commit.
    #[must_use]
    pub const fn tree(&self) -> TreeState {
        self.tree
    }
}

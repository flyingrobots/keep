//! This module owns one entry of the import-direction exception register.

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// An adapter-owned name a governed file is allowed to name, and its owner.
///
/// The same shape serves the register a policy holds and the entries a
/// check used. Entries order by file, then name, then owner, as UTF-8
/// bytes. That is the order of the `exceptions_used` array.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ExceptionEntry {
    file: String,
    name: String,
    owner: String,
}

impl ExceptionEntry {
    /// Admits the importing file, the name it writes and the owning issue.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError`] when the file is not a bounded
    /// repository-relative path or the name or owner is not bounded text.
    pub fn new(file: &str, name: &str, owner: &str) -> Result<Self, WitnessError> {
        Ok(Self {
            file: witness_text::source_path(WitnessField::ExceptionFile, file)?,
            name: witness_text::name(WitnessField::ExceptionName, name)?,
            owner: witness_text::name(WitnessField::ExceptionOwner, owner)?,
        })
    }

    /// Repository-relative path of the importing file.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The adapter-owned name as the file writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The issue that retires the exception.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }
}

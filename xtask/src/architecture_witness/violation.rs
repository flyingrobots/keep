//! This module owns one discovered violation of the import-direction law.

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// An adapter-owned name a governed file names with no exception.
///
/// Violations order by file, then name, as UTF-8 bytes. That is the order of
/// the `violations` array.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Violation {
    file: String,
    name: String,
}

impl Violation {
    /// Admits the importing file and the name as the file writes it.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError`] when the file is not a bounded
    /// repository-relative path or the name is not bounded text.
    pub fn new(file: &str, name: &str) -> Result<Self, WitnessError> {
        Ok(Self {
            file: witness_text::source_path(WitnessField::ViolationFile, file)?,
            name: witness_text::name(WitnessField::ViolationName, name)?,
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
}

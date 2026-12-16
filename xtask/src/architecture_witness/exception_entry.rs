//! This module owns one entry of the architectural exception register as a
//! witness and a policy carry it.

use std::collections::BTreeSet;

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// One file allowed to write one adapter-owned name, with who answers for
/// it, what retires it and which decision record approves it.
///
/// The fields and their names are the register's. The register's free-text
/// rationale is not carried: the decision record the entry cites is the
/// durable statement of why. This type bounds each field; the register's
/// own law holds the owner to a login, the issue to `owner/repo#N` and the
/// record to a path under `docs/adr/`.
///
/// Entries order by file, then name, then the remaining fields, as UTF-8
/// bytes. A register and a witness hold at most one entry for one file and
/// name, so file and name alone decide the order of any admitted list.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ExceptionEntry {
    file: String,
    name: String,
    owner: String,
    retirement_issue: String,
    approving_adr: String,
}

impl ExceptionEntry {
    /// Admits the scope's file and name, the owner, the retirement issue
    /// and the approving decision record.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError`] when the file or the decision record is not
    /// a bounded repository-relative path, or another field is not bounded
    /// text.
    pub fn new(
        file: &str,
        name: &str,
        owner: &str,
        retirement_issue: &str,
        approving_adr: &str,
    ) -> Result<Self, WitnessError> {
        Ok(Self {
            file: witness_text::source_path(WitnessField::ExceptionFile, file)?,
            name: witness_text::name(WitnessField::ExceptionName, name)?,
            owner: witness_text::name(WitnessField::ExceptionOwner, owner)?,
            retirement_issue: witness_text::name(
                WitnessField::ExceptionRetirementIssue,
                retirement_issue,
            )?,
            approving_adr: witness_text::source_path(
                WitnessField::ExceptionApprovingAdr,
                approving_adr,
            )?,
        })
    }

    /// Repository-relative path of the one file the exception covers.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The one adapter-owned name the file may write.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The GitHub login of the maintainer who answers for the exception.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The issue that removes the exception, written `owner/repo#N`.
    #[must_use]
    pub fn retirement_issue(&self) -> &str {
        &self.retirement_issue
    }

    /// Repository-relative path of the decision record that approves it.
    #[must_use]
    pub fn approving_adr(&self) -> &str {
        &self.approving_adr
    }

    fn shares_scope_with(&self, other: &Self) -> bool {
        self.file == other.file && self.name == other.name
    }
}

/// Requires at most one entry for one file and name.
///
/// The set orders by file and name first, so two entries with one scope are
/// neighbours.
pub(super) fn distinct_scopes(entries: &BTreeSet<ExceptionEntry>) -> Result<(), WitnessError> {
    let repeated = entries
        .iter()
        .zip(entries.iter().skip(1))
        .find(|(earlier, later)| earlier.shares_scope_with(later));
    repeated.map_or(Ok(()), |(entry, _)| {
        Err(WitnessError::ExceptionScopeRepeated {
            file: entry.file.clone(),
            name: entry.name.clone(),
        })
    })
}

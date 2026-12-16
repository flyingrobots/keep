//! This module owns the record of one architectural exception and the law
//! every record satisfies before a check may rely on it.
//!
//! An exception lets one file write one name that an architectural law would
//! otherwise refuse. Every field is required: the record has no default and
//! no constructor that fills one in, so an entry that omits its owner, its
//! rationale, its retirement issue or its decision record does not compile.
//! A field that is present but blank, malformed or too wide is refused here
//! with a typed `ExceptionRecordError`, and so is an entry whose decision
//! record does not name the entry's file and name on one line. The law performs no
//! network access: it does not ask whether the retirement issue is open.
//!
//! The owner, the retirement issue and the record path stay plain string
//! fields by choice, held to their form by `admit` when the ratchet runs.
//! A `const fn` constructor could reject a malformed literal at compile
//! time; I keep one law and one typed refusal for every field instead of
//! splitting the checks between the compiler and the ratchet.

use std::path::Path;

use xtask::protocol_admission::posix_relative_path;

use super::decision_record::{DecisionRecords, ScopeMention, is_decision_record_path};
use super::exception_record_error::{ExceptionRecordError, ExceptionRecordRefusal};

/// Characters that would let one scope select more than one file.
const PATTERN_CHARACTERS: [char; 6] = ['*', '?', '[', ']', '{', '}'];

/// The one file and the one name an exception covers.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ExceptionScope {
    /// Repository-relative path of the one Rust source file.
    pub(crate) file: &'static str,
    /// The one name, as the file writes it.
    pub(crate) name: &'static str,
}

/// One named departure from an architectural law.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArchitecturalException {
    /// What the exception covers, and nothing wider.
    pub(crate) scope: ExceptionScope,
    /// GitHub login of the maintainer who answers for the exception.
    pub(crate) owner: &'static str,
    /// Why the law cannot hold here yet.
    pub(crate) rationale: &'static str,
    /// The issue that removes the exception, written `owner/repo#N`.
    pub(crate) retirement_issue: &'static str,
    /// The decision record that names this scope, `docs/adr/NNNN-slug.md`.
    pub(crate) approving_adr: &'static str,
}

impl ArchitecturalException {
    /// Holds every field to its form, and the cited decision record to one
    /// of `records` that names this entry's file and name.
    pub(super) fn admit(&self, records: &DecisionRecords) -> Result<(), ExceptionRecordError> {
        let refusal = self.malformed_field().or_else(|| {
            match records.mention(self.approving_adr, self.scope) {
                ScopeMention::RecordMissing => Some(ExceptionRecordRefusal::DecisionRecordMissing),
                ScopeMention::FileOmitted => Some(ExceptionRecordRefusal::DecisionRecordOmitsFile),
                ScopeMention::NameOmitted => Some(ExceptionRecordRefusal::DecisionRecordOmitsName),
                ScopeMention::Split => Some(ExceptionRecordRefusal::DecisionRecordSplitsScope),
                ScopeMention::Named => None,
            }
        });
        refusal.map_or(Ok(()), |refusal| {
            Err(ExceptionRecordError {
                exception: *self,
                refusal,
            })
        })
    }

    /// The first field, in declaration order, whose form is refused.
    fn malformed_field(&self) -> Option<ExceptionRecordRefusal> {
        let forms = [
            (
                is_one_source_file(self.scope.file),
                ExceptionRecordRefusal::ScopeNotOneFile,
            ),
            (
                is_one_name(self.scope.name),
                ExceptionRecordRefusal::ScopeNotOneName,
            ),
            (is_login(self.owner), ExceptionRecordRefusal::OwnerNotALogin),
            (
                !self.rationale.trim().is_empty(),
                ExceptionRecordRefusal::RationaleMissing,
            ),
            (
                is_issue_reference(self.retirement_issue),
                ExceptionRecordRefusal::RetirementIssueMalformed,
            ),
            (
                is_decision_record_path(self.approving_adr),
                ExceptionRecordRefusal::DecisionRecordMisplaced,
            ),
        ];
        forms
            .into_iter()
            .find(|(holds, _)| !holds)
            .map(|(_, refusal)| refusal)
    }
}

fn is_one_source_file(file: &str) -> bool {
    posix_relative_path(file).is_ok()
        && Path::new(file).extension().is_some_and(|kind| kind == "rs")
        && !file
            .chars()
            .any(|character| character.is_whitespace() || PATTERN_CHARACTERS.contains(&character))
}

fn is_one_name(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    starts
        && name != "_"
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn is_login(login: &str) -> bool {
    !login.is_empty()
        && !login.starts_with('-')
        && !login.ends_with('-')
        && login
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn is_issue_reference(reference: &str) -> bool {
    let Some((repository, number)) = reference.split_once('#') else {
        return false;
    };
    let Some((owner, name)) = repository.split_once('/') else {
        return false;
    };
    let named = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        });
    let numbered = !number.is_empty()
        && !number.starts_with('0')
        && number.chars().all(|digit| digit.is_ascii_digit());
    is_login(owner) && named && numbered
}

#[cfg(test)]
#[path = "architectural_exception_tests.rs"]
mod tests;

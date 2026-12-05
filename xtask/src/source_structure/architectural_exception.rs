//! This module owns the record of one architectural exception and the law
//! every record satisfies before a check may rely on it.
//!
//! An exception lets one file write one name that an architectural law would
//! otherwise refuse. Every field is required: the record has no default and
//! no constructor that fills one in, so an entry that omits its owner, its
//! rationale, its retirement issue or its approving decision record does not
//! compile. A field that is present but blank, malformed or too wide is
//! refused here with a typed [`ExceptionRecordError`]. The law performs no
//! network access: it does not ask whether the retirement issue is open.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use crate::diagnostic::escaped_controls;
use xtask::protocol_admission::posix_relative_path;

/// The directory that holds numbered decision records.
const DECISION_RECORD_DIRECTORY: &str = "docs/adr/";
/// The digits that begin a decision record's file name.
const DECISION_RECORD_NUMBER_DIGITS: usize = 4;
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
    /// The decision record that approved it, `docs/adr/NNNN-slug.md`.
    pub(crate) approving_adr: &'static str,
}

/// Why one record is refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExceptionRecordRefusal {
    /// The scope's file is not one repository-relative Rust source file.
    ScopeNotOneFile,
    /// The scope's name is not one identifier.
    ScopeNotOneName,
    /// The owner is not one GitHub login.
    OwnerNotALogin,
    /// The rationale is empty or blank.
    RationaleMissing,
    /// The retirement issue is not written `owner/repo#N`.
    RetirementIssueMalformed,
    /// The approving record is not `docs/adr/NNNN-slug.md`.
    DecisionRecordMisplaced,
    /// The approving record is not among the repository's files.
    DecisionRecordMissing,
}

/// A record the law refuses, with the reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ExceptionRecordError {
    /// The refused record, whole, so the diagnostic can name its scope.
    pub(crate) exception: ArchitecturalException,
    /// The first field, in declaration order, that fails.
    pub(crate) refusal: ExceptionRecordRefusal,
}

impl ArchitecturalException {
    /// Holds every field to its form, and the approving record to a file in
    /// `present`, the repository-relative paths the repository holds.
    pub(super) fn admit(&self, present: &BTreeSet<String>) -> Result<(), ExceptionRecordError> {
        let checks = [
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
            (
                present.contains(self.approving_adr),
                ExceptionRecordRefusal::DecisionRecordMissing,
            ),
        ];
        checks
            .into_iter()
            .find(|(holds, _)| !holds)
            .map_or(Ok(()), |(_, refusal)| {
                Err(ExceptionRecordError {
                    exception: *self,
                    refusal,
                })
            })
    }
}

/// Whether `path` could be an approving decision record, by its form alone.
pub(super) fn is_decision_record_path(path: &str) -> bool {
    path.strip_prefix(DECISION_RECORD_DIRECTORY)
        .and_then(|file| file.strip_suffix(".md"))
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(number, slug)| {
            number.len() == DECISION_RECORD_NUMBER_DIGITS
                && number.chars().all(|digit| digit.is_ascii_digit())
                && is_slug(slug)
        })
}

fn is_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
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

impl fmt::Display for ExceptionRecordError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let exception = &self.exception;
        quoted(
            formatter,
            "architectural exception for ",
            exception.scope.name,
        )?;
        quoted(formatter, " in ", exception.scope.file)?;
        match self.refusal {
            ExceptionRecordRefusal::ScopeNotOneFile => {
                formatter.write_str(" does not cover exactly one Rust source file")
            }
            ExceptionRecordRefusal::ScopeNotOneName => {
                formatter.write_str(" does not cover exactly one name")
            }
            ExceptionRecordRefusal::OwnerNotALogin => {
                quoted(formatter, " has the owner ", exception.owner)?;
                formatter.write_str(", which is not one GitHub login")
            }
            ExceptionRecordRefusal::RationaleMissing => formatter.write_str(" states no rationale"),
            ExceptionRecordRefusal::RetirementIssueMalformed => {
                quoted(
                    formatter,
                    " has the retirement issue ",
                    exception.retirement_issue,
                )?;
                formatter.write_str(", which is not written `owner/repo#N`")
            }
            ExceptionRecordRefusal::DecisionRecordMisplaced => {
                quoted(
                    formatter,
                    " names the decision record ",
                    exception.approving_adr,
                )?;
                formatter.write_str(", which is not written `docs/adr/NNNN-slug.md`")
            }
            ExceptionRecordRefusal::DecisionRecordMissing => {
                quoted(
                    formatter,
                    " names the decision record ",
                    exception.approving_adr,
                )?;
                formatter.write_str(", which the repository does not hold")
            }
        }
    }
}

impl std::error::Error for ExceptionRecordError {}

/// Writes `text` in backticks after `prefix`, with control characters escaped.
pub(super) fn quoted(formatter: &mut fmt::Formatter<'_>, prefix: &str, text: &str) -> fmt::Result {
    write!(formatter, "{prefix}`")?;
    escaped_controls(formatter, text)?;
    formatter.write_str("`")
}

#[cfg(test)]
#[path = "architectural_exception_tests.rs"]
mod tests;

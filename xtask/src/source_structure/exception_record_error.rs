//! This module owns the typed refusal of one architectural exception record
//! and its diagnostic.
//!
//! Every diagnostic names the scope, the field that fails, and the file to
//! edit, so a refusal read in a CI log is actionable without the source.

#![allow(
    dead_code,
    unused_imports,
    reason = "the laws land red; the next commit implements them"
)]

use std::fmt;

use crate::diagnostic::escaped_controls;

use super::architectural_exception::ArchitecturalException;

/// The file that holds the committed register, repository-relative.
pub(super) const REGISTER_FILE: &str = "xtask/src/source_structure/exception_register.rs";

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
    /// The cited record is not `docs/adr/NNNN-slug.md`.
    DecisionRecordMisplaced,
    /// The cited record is not among the repository's files.
    DecisionRecordMissing,
    /// The cited record does not hold the scope's file in backticks.
    DecisionRecordOmitsFile,
    /// The cited record holds the file and not the scope's name in backticks.
    DecisionRecordOmitsName,
}

/// A record the law refuses, with the reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ExceptionRecordError {
    /// The refused record, whole, so the diagnostic can name its scope.
    pub(crate) exception: ArchitecturalException,
    /// The first field, in declaration order, that fails.
    pub(crate) refusal: ExceptionRecordRefusal,
}

/// One refusal as a lead, the offending field value if one is quoted, and
/// a tail.
type Clause = (&'static str, Option<&'static str>, &'static str);

impl ExceptionRecordError {
    const fn clause(&self) -> Clause {
        let exception = &self.exception;
        let record = Some(exception.approving_adr);
        match self.refusal {
            ExceptionRecordRefusal::ScopeNotOneFile => {
                (" does not cover exactly one Rust source file", None, "")
            }
            ExceptionRecordRefusal::ScopeNotOneName => {
                (" does not cover exactly one name", None, "")
            }
            ExceptionRecordRefusal::OwnerNotALogin => (
                " has the owner ",
                Some(exception.owner),
                ", which is not one GitHub login",
            ),
            ExceptionRecordRefusal::RationaleMissing => (" states no rationale", None, ""),
            ExceptionRecordRefusal::RetirementIssueMalformed => (
                " has the retirement issue ",
                Some(exception.retirement_issue),
                ", which is not written `owner/repo#N`",
            ),
            ExceptionRecordRefusal::DecisionRecordMisplaced => (
                " cites the decision record ",
                record,
                ", which is not written `docs/adr/NNNN-slug.md`",
            ),
            ExceptionRecordRefusal::DecisionRecordMissing => (
                " cites the decision record ",
                record,
                ", which the repository does not hold",
            ),
            ExceptionRecordRefusal::DecisionRecordOmitsFile => (
                " cites the decision record ",
                record,
                ", which does not name that file in backticks",
            ),
            ExceptionRecordRefusal::DecisionRecordOmitsName => (
                " cites the decision record ",
                record,
                ", which does not name that item in backticks",
            ),
        }
    }
}

impl fmt::Display for ExceptionRecordError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scope = self.exception.scope;
        let (lead, field, tail) = self.clause();
        quoted(formatter, "architectural exception for ", scope.name)?;
        quoted(formatter, " in ", scope.file)?;
        match field {
            Some(field) => quoted(formatter, lead, field)?,
            None => formatter.write_str(lead)?,
        }
        formatter.write_str(tail)?;
        Ok(())
    }
}

impl std::error::Error for ExceptionRecordError {}

/// Writes `text` in backticks after `prefix`, with control characters escaped.
pub(super) fn quoted(formatter: &mut fmt::Formatter<'_>, prefix: &str, text: &str) -> fmt::Result {
    write!(formatter, "{prefix}`")?;
    escaped_controls(formatter, text)?;
    formatter.write_str("`")
}

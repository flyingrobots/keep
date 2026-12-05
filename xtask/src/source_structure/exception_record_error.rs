//! This module owns the typed refusal of one architectural exception record
//! and its diagnostic.
//!
//! Every diagnostic names the scope, the field that fails, and the file to
//! edit, so a refusal read in a CI log is actionable without the source.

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
    /// The cited record holds the file and the name, and never on one line.
    DecisionRecordSplitsScope,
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
            about_the_record => (
                " cites the decision record ",
                Some(exception.approving_adr),
                about_the_record.record_fault(),
            ),
        }
    }
}

impl ExceptionRecordRefusal {
    /// What is wrong with the cited record; empty for a refusal that is
    /// not about the record, which `clause` words itself.
    const fn record_fault(self) -> &'static str {
        match self {
            Self::DecisionRecordMisplaced => ", which is not written `docs/adr/NNNN-slug.md`",
            Self::DecisionRecordMissing => ", which the repository does not hold",
            Self::DecisionRecordOmitsFile => ", which does not name that file in backticks",
            Self::DecisionRecordOmitsName => ", which does not name that item in backticks",
            Self::DecisionRecordSplitsScope => {
                ", which must name that file and that item in backticks on one line"
            }
            Self::ScopeNotOneFile
            | Self::ScopeNotOneName
            | Self::OwnerNotALogin
            | Self::RationaleMissing
            | Self::RetirementIssueMalformed => "",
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
        quoted(formatter, "; edit the entry in ", REGISTER_FILE)
    }
}

impl std::error::Error for ExceptionRecordError {}

/// Writes `text` in backticks after `prefix`, with control characters escaped.
pub(super) fn quoted(formatter: &mut fmt::Formatter<'_>, prefix: &str, text: &str) -> fmt::Result {
    write!(formatter, "{prefix}`")?;
    escaped_controls(formatter, text)?;
    formatter.write_str("`")
}

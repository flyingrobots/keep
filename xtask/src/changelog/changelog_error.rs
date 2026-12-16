//! This module owns the typed refusals of the changelog commands.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::bounded_process::ProcessError;

use super::release_identity::{CommitId, PullRequestNumber, ReleaseVersion};
use super::section::MalformedSection;

/// A changelog command refusal. Each variant names the state it observed.
pub(crate) enum ChangelogError {
    /// The pull request changes `CHANGELOG.md`, which only a release writes.
    EditsChangelog { head_ref: String },
    /// A required environment variable is absent or not Unicode.
    Environment {
        variable: &'static str,
        problem: EnvironmentProblem,
    },
    /// A value is not in the spelling its argument or variable requires.
    InvalidValue {
        field: &'static str,
        observed: String,
    },
    /// The command line does not match the command's usage.
    Usage(&'static str),
    /// A first-parent commit in the range names no pull request.
    UnattributedCommit { commit: CommitId, subject: String },
    /// Git's first-parent listing has a line this command cannot read.
    FirstParentListing { line: String },
    /// Two first-parent commits, or two recorded blocks, name one pull request.
    DuplicatePullRequest { number: PullRequestNumber },
    /// Two recorded blocks name one merge commit.
    DuplicateMergeCommit { commit: CommitId },
    /// GitHub's answer for a pull request is not the reviewed shape.
    PullRequestResponse {
        number: PullRequestNumber,
        problem: &'static str,
    },
    /// GitHub names a different merge commit than the first-parent line.
    MergeCommitMismatch {
        number: PullRequestNumber,
        expected: CommitId,
        observed: String,
    },
    /// A section is neither an entry nor `none:`.
    MalformedSection {
        number: PullRequestNumber,
        reason: MalformedSection,
    },
    /// A release-inputs record is not in its canonical format.
    Record { line: usize, problem: RecordProblem },
    /// A recorded section digest does not match its recorded text.
    SectionDigestMismatch {
        number: PullRequestNumber,
        recorded: String,
        computed: String,
    },
    /// `CHANGELOG.md` has no `## [Unreleased]` heading to fold under.
    NoUnreleasedHeading,
    /// `CHANGELOG.md` already has a section for this version.
    ReleaseAlreadyPresent { version: ReleaseVersion },
    /// An external program could not be run to completion.
    Process {
        program: &'static str,
        source: ProcessError,
    },
    /// An external program ran and reported failure.
    ProcessFailed {
        program: &'static str,
        code: Option<i32>,
        stderr: String,
    },
    /// A repository file could not be read or written.
    File {
        path: PathBuf,
        action: &'static str,
        source: io::Error,
    },
    /// Command output could not be written.
    Output(io::Error),
    /// The host clock is before 1970 or beyond 9999.
    Clock,
}

/// Why an environment variable was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EnvironmentProblem {
    Absent,
    NotUnicode,
}

/// Why a release-inputs record was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecordProblem {
    Expected(&'static str),
    Encoding,
    Noncanonical,
    SectionTooLong,
    TooLarge,
    TrailingBytes,
    Truncated,
}

impl fmt::Debug for ChangelogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for EnvironmentProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Absent => "absent",
            Self::NotUnicode => "not Unicode",
        })
    }
}

impl fmt::Display for MalformedSection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnclosedFence => "an unclosed code fence",
            Self::UnterminatedComment => "an unterminated `<!--` comment",
            Self::NestedHeading => "a heading inside the section",
            Self::EntriesAfterNone => "entries after `none:`",
        })
    }
}

impl fmt::Display for RecordProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expected(expected) => write!(formatter, "expected {expected}"),
            Self::Encoding => formatter.write_str("not UTF-8"),
            Self::Noncanonical => formatter.write_str("not the canonical encoding"),
            Self::SectionTooLong => formatter.write_str("section text exceeds 262,144 bytes"),
            Self::TooLarge => formatter.write_str("record exceeds 16 MiB"),
            Self::TrailingBytes => formatter.write_str("bytes follow the last block"),
            Self::Truncated => formatter.write_str("record ends early"),
        }
    }
}

impl Error for ChangelogError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Process { source, .. } => Some(source),
            Self::File { source, .. } | Self::Output(source) => Some(source),
            _ => None,
        }
    }
}

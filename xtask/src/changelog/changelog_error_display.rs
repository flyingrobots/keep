//! This module owns the stable single-line diagnostics of changelog refusals.
//! Every untrusted field (a branch name, a commit subject, a description
//! fragment, a recorded digest) is written with its control characters escaped.

use std::fmt;

use crate::diagnostic::{escaped_controls, escaped_path};

use super::changelog_error::ChangelogError;

impl fmt::Display for ChangelogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EditsChangelog { .. }
            | Self::Environment { .. }
            | Self::InvalidValue { .. }
            | Self::Usage(_) => command(self, formatter),
            Self::UnattributedCommit { .. }
            | Self::FirstParentListing { .. }
            | Self::DuplicatePullRequest { .. }
            | Self::DuplicateMergeCommit { .. }
            | Self::PullRequestResponse { .. }
            | Self::MergeCommitMismatch { .. }
            | Self::MalformedSection { .. } => source(self, formatter),
            Self::Record { .. }
            | Self::SectionDigestMismatch { .. }
            | Self::NoUnreleasedHeading
            | Self::ReleaseAlreadyPresent { .. } => document(self, formatter),
            Self::Process { .. }
            | Self::ProcessFailed { .. }
            | Self::File { .. }
            | Self::Output(_)
            | Self::Clock => host(self, formatter),
        }
    }
}

fn command(error: &ChangelogError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match error {
        ChangelogError::EditsChangelog { head_ref } => {
            formatter.write_str("pull request from `")?;
            escaped_controls(formatter, head_ref)?;
            formatter.write_str(
                "` edits CHANGELOG.md; describe the change in the description's \
                 `## Changelog` section instead, because only \
                 `cargo xtask changelog release` writes CHANGELOG.md",
            )
        }
        ChangelogError::Environment { variable, problem } => {
            write!(formatter, "environment variable {variable} is {problem}")
        }
        ChangelogError::InvalidValue { field, observed } => {
            write!(formatter, "{field} is not admitted: `")?;
            escaped_controls(formatter, observed)?;
            formatter.write_str("`")
        }
        ChangelogError::Usage(usage) => write!(formatter, "usage: cargo xtask changelog {usage}"),
        _ => Ok(()),
    }
}

fn source(error: &ChangelogError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match error {
        ChangelogError::UnattributedCommit { commit, subject } => {
            write!(
                formatter,
                "first-parent commit {commit} names no pull request: `"
            )?;
            escaped_controls(formatter, subject)?;
            formatter.write_str("`; release ranges hold only pull request merges")
        }
        ChangelogError::FirstParentListing { line } => {
            formatter.write_str("git first-parent listing line is unreadable: `")?;
            escaped_controls(formatter, line)?;
            formatter.write_str("`")
        }
        ChangelogError::DuplicatePullRequest { number } => {
            write!(formatter, "pull request #{number} appears twice")
        }
        ChangelogError::DuplicateMergeCommit { commit } => {
            write!(formatter, "merge commit {commit} appears twice")
        }
        ChangelogError::PullRequestResponse { number, problem } => {
            write!(formatter, "gh answer for pull request #{number}: {problem}")
        }
        ChangelogError::MergeCommitMismatch {
            number,
            expected,
            observed,
        } => {
            write!(formatter, "pull request #{number} merged as `")?;
            escaped_controls(formatter, observed)?;
            write!(
                formatter,
                "`, but the first-parent line merged it as {expected}"
            )
        }
        ChangelogError::MalformedSection { number, reason } => write!(
            formatter,
            "pull request #{number} has a `## Changelog` section with {reason}; \
             fix its description before releasing"
        ),
        _ => Ok(()),
    }
}

fn document(error: &ChangelogError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match error {
        ChangelogError::Record { line, problem } => {
            write!(formatter, "release-inputs record line {line}: {problem}")
        }
        ChangelogError::SectionDigestMismatch {
            number,
            recorded,
            computed,
        } => {
            write!(
                formatter,
                "release-inputs record for #{number} records SHA-256 `"
            )?;
            escaped_controls(formatter, recorded)?;
            write!(formatter, "`, but its section text digests to {computed}")
        }
        ChangelogError::NoUnreleasedHeading => {
            formatter.write_str("CHANGELOG.md has no `## [Unreleased]` heading")
        }
        ChangelogError::ReleaseAlreadyPresent { version } => {
            write!(
                formatter,
                "CHANGELOG.md already has a `## [{version}]` section"
            )
        }
        _ => Ok(()),
    }
}

fn host(error: &ChangelogError, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match error {
        ChangelogError::Process { program, source } => {
            write!(formatter, "cannot run {program}: {source}")
        }
        ChangelogError::ProcessFailed {
            program,
            code,
            stderr,
        } => {
            write!(formatter, "{program} failed with exit code {code:?}: ")?;
            escaped_controls(formatter, stderr)
        }
        ChangelogError::File {
            path,
            action,
            source,
        } => {
            write!(formatter, "cannot {action} ")?;
            escaped_path(formatter, path)?;
            write!(formatter, ": {source}")
        }
        ChangelogError::Output(source) => {
            write!(formatter, "cannot write changelog output: {source}")
        }
        ChangelogError::Clock => formatter.write_str("the host clock is outside 1970 to 9999"),
        _ => Ok(()),
    }
}

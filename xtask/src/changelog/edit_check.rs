//! This module owns the `PR Changelog` check: a pull request may describe its
//! change in a `## Changelog` section, and may not edit `CHANGELOG.md`.
//!
//! The section never fails the check. A missing, empty, `none:` or unreadable
//! section passes; an unreadable one is reported so its author can fix it
//! before a release refuses it. Only an edit to `CHANGELOG.md` fails, and two
//! edits are exempt: a release branch (`release/*`) in the base repository,
//! where the release command writes the file, and a pull request created
//! before [`EDIT_CUTOFF`], which may keep the edit it was opened with.

use std::ffi::OsString;

use super::changelog_error::{ChangelogError, EnvironmentProblem};
use super::section::{SectionKind, section_kind};
use super::utc_instant::UtcInstant;

/// Pull requests created strictly before this instant may keep a
/// `CHANGELOG.md` edit: the transition cutoff of flyingrobots/keep#383.
pub(super) const EDIT_CUTOFF: &str = "2026-12-16T20:00:00Z";
const CHANGELOG_PATH: &str = "CHANGELOG.md";
const RELEASE_BRANCH_PREFIX: &str = "release/";

/// The facts about one pull request that the check reads.
pub(super) struct PullRequestFacts {
    pub(super) body: String,
    pub(super) changed_paths: String,
    pub(super) head_ref: String,
    pub(super) created_at: UtcInstant,
    pub(super) head_origin: HeadOrigin,
}

/// Whether the pull request's head branch lives in the base repository.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HeadOrigin {
    BaseRepository,
    Fork,
}

/// The accepted pull request, as the check found it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[must_use]
pub(super) struct CheckReport {
    pub(super) section: SectionKind,
    pub(super) changelog: ChangelogEdit,
}

/// What the pull request does to `CHANGELOG.md`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChangelogEdit {
    Untouched,
    ExemptReleaseBranch,
    ExemptCreatedBeforeCutoff,
}

/// Checks one pull request.
///
/// # Errors
///
/// Returns [`ChangelogError::EditsChangelog`] when the pull request changes
/// `CHANGELOG.md` and no exemption applies.
pub(super) fn check(facts: &PullRequestFacts) -> Result<CheckReport, ChangelogError> {
    let section = section_kind(&facts.body);
    let changelog = changelog_edit(facts)?;
    Ok(CheckReport { section, changelog })
}

fn changelog_edit(facts: &PullRequestFacts) -> Result<ChangelogEdit, ChangelogError> {
    if !facts
        .changed_paths
        .lines()
        .any(|path| path == CHANGELOG_PATH)
    {
        return Ok(ChangelogEdit::Untouched);
    }
    if facts.head_origin == HeadOrigin::BaseRepository
        && facts.head_ref.starts_with(RELEASE_BRANCH_PREFIX)
    {
        return Ok(ChangelogEdit::ExemptReleaseBranch);
    }
    let cutoff = UtcInstant::parse(EDIT_CUTOFF).ok_or_else(|| ChangelogError::InvalidValue {
        field: "the edit cutoff",
        observed: EDIT_CUTOFF.to_owned(),
    })?;
    if facts.created_at < cutoff {
        return Ok(ChangelogEdit::ExemptCreatedBeforeCutoff);
    }
    Err(ChangelogError::EditsChangelog {
        head_ref: facts.head_ref.clone(),
    })
}

/// Reads the facts from the variables the `PR Changelog` workflow sets:
/// `PR_BODY`, `CHANGED_PATHS` (one path per line), `HEAD_REF`,
/// `PR_CREATED_AT`, `HEAD_REPO` and `BASE_REPO`. Every one must be present;
/// `PR_BODY` and `CHANGED_PATHS` may be empty.
///
/// # Errors
///
/// Refuses an absent or non-Unicode variable and a malformed creation time.
pub(super) fn facts_from(
    lookup: impl Fn(&'static str) -> Option<OsString>,
) -> Result<PullRequestFacts, ChangelogError> {
    let read = |variable| {
        lookup(variable)
            .ok_or(ChangelogError::Environment {
                variable,
                problem: EnvironmentProblem::Absent,
            })?
            .into_string()
            .map_err(|_| ChangelogError::Environment {
                variable,
                problem: EnvironmentProblem::NotUnicode,
            })
    };
    let created = read("PR_CREATED_AT")?;
    let created_at = UtcInstant::parse(&created).ok_or(ChangelogError::InvalidValue {
        field: "PR_CREATED_AT",
        observed: created,
    })?;
    let head_repository = read("HEAD_REPO")?;
    let base_repository = read("BASE_REPO")?;
    let head_origin = if !head_repository.is_empty() && head_repository == base_repository {
        HeadOrigin::BaseRepository
    } else {
        HeadOrigin::Fork
    };
    Ok(PullRequestFacts {
        body: read("PR_BODY")?,
        changed_paths: read("CHANGED_PATHS")?,
        head_ref: read("HEAD_REF")?,
        created_at,
        head_origin,
    })
}

#[cfg(test)]
#[path = "edit_check_tests.rs"]
mod tests;

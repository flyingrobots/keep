//! This module owns the inputs of one release section, in canonical order,
//! and the rendering of that section from them alone.
//!
//! A release section is a pure function of these inputs: the version, the
//! date, and for each merged pull request its number, merge commit, merge time
//! and section text. The same inputs render the same bytes whatever order they
//! were gathered in, which is why `release --write` commits them beside
//! `CHANGELOG.md`: a description edited after the release cannot change what
//! the release said.

use std::collections::BTreeSet;

use super::changelog_error::ChangelogError;
use super::entry_render::entry_lines;
use super::release_identity::{CommitId, PullRequestNumber, ReleaseVersion};
use super::section::{SectionKind, SectionText};
use super::utc_instant::{ReleaseDate, UtcInstant};

/// One merged pull request as a release reads it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ReleaseChange {
    pub(super) number: PullRequestNumber,
    pub(super) merge_commit: CommitId,
    pub(super) merged_at: UtcInstant,
    pub(super) section: SectionText,
}

/// The first-parent range a release covers, as resolved commits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ReleaseRange {
    pub(super) from: CommitId,
    pub(super) to: CommitId,
}

/// Everything a release section is rendered from.
#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use]
pub(super) struct ReleaseInputs {
    version: ReleaseVersion,
    date: ReleaseDate,
    range: ReleaseRange,
    changes: Vec<ReleaseChange>,
}

impl ReleaseInputs {
    /// Admits a release's inputs in canonical order: newest merge first, and
    /// the higher pull request number first between equal merge times.
    ///
    /// # Errors
    ///
    /// Refuses a pull request or merge commit that appears twice.
    pub(super) fn new(
        version: ReleaseVersion,
        date: ReleaseDate,
        range: ReleaseRange,
        mut changes: Vec<ReleaseChange>,
    ) -> Result<Self, ChangelogError> {
        let mut numbers = BTreeSet::new();
        let mut commits = BTreeSet::new();
        for change in &changes {
            if !numbers.insert(change.number) {
                return Err(ChangelogError::DuplicatePullRequest {
                    number: change.number,
                });
            }
            if !commits.insert(change.merge_commit.clone()) {
                return Err(ChangelogError::DuplicateMergeCommit {
                    commit: change.merge_commit.clone(),
                });
            }
        }
        changes.sort_by(|left, right| {
            (right.merged_at, right.number).cmp(&(left.merged_at, left.number))
        });
        Ok(Self {
            version,
            date,
            range,
            changes,
        })
    }

    pub(super) const fn version(&self) -> &ReleaseVersion {
        &self.version
    }

    pub(super) const fn date(&self) -> ReleaseDate {
        self.date
    }

    pub(super) const fn range(&self) -> &ReleaseRange {
        &self.range
    }

    pub(super) fn changes(&self) -> &[ReleaseChange] {
        &self.changes
    }

    /// Renders the release section: `## [VERSION] - DATE`, then one entry per
    /// pull request whose section is an entry, newest first. Sections that
    /// are missing, empty or `none:` add nothing.
    ///
    /// # Errors
    ///
    /// Refuses a section that is neither an entry nor `none:`, naming its
    /// pull request, rather than guess what its author meant.
    pub(super) fn render(&self) -> Result<String, ChangelogError> {
        let mut lines = Vec::new();
        for change in &self.changes {
            match change.section.kind() {
                SectionKind::Entry => {
                    lines.extend(entry_lines(change.number, change.section.as_str()));
                }
                SectionKind::Malformed(reason) => {
                    return Err(ChangelogError::MalformedSection {
                        number: change.number,
                        reason,
                    });
                }
                SectionKind::Missing | SectionKind::Empty | SectionKind::NoEntry => {}
            }
        }
        let heading = format!("## [{}] - {}\n", self.version, self.date);
        if lines.is_empty() {
            return Ok(heading);
        }
        Ok(format!("{heading}\n{}\n", lines.join("\n")))
    }
}

#[cfg(test)]
#[path = "release_inputs_tests.rs"]
mod tests;

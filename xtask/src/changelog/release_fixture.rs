//! This module owns the recorded release fixture: a first-parent listing,
//! the `gh pr view` answer recorded for each of its merges, and the golden
//! section and release-inputs record they render to.

use super::changelog_error::ChangelogError;
use super::first_parent::{FirstParentMerge, merges};
use super::gh_pull_request::admit;
use super::release_identity::{CommitId, ReleaseVersion};
use super::release_inputs::{ReleaseChange, ReleaseInputs, ReleaseRange};
use super::utc_instant::ReleaseDate;

pub(super) const FIRST_PARENT: &str = include_str!("fixtures/release/first_parent.txt");
pub(super) const RELEASE_GOLDEN: &str = include_str!("fixtures/release/release.golden.txt");
pub(super) const RECORD_GOLDEN: &str =
    include_str!("fixtures/release/release.golden.release-inputs");
const GH_ANSWERS: [(&str, &str); 6] = [
    ("501", include_str!("fixtures/release/gh/501.json")),
    ("502", include_str!("fixtures/release/gh/502.json")),
    ("503", include_str!("fixtures/release/gh/503.json")),
    ("504", include_str!("fixtures/release/gh/504.json")),
    ("505", include_str!("fixtures/release/gh/505.json")),
    ("506", include_str!("fixtures/release/gh/506.json")),
];

pub(super) const fn fixture_error(what: &'static str) -> ChangelogError {
    ChangelogError::Usage(what)
}

/// The recorded `gh` answer for each merge of the recorded first-parent line.
pub(super) fn recorded_changes() -> Result<Vec<ReleaseChange>, ChangelogError> {
    merges(FIRST_PARENT)?
        .iter()
        .map(|merge| admit(merge, answer(merge)?))
        .collect()
}

/// The recorded merge of one pull request.
pub(super) fn recorded_merge(number: &str) -> Result<FirstParentMerge, ChangelogError> {
    merges(FIRST_PARENT)?
        .into_iter()
        .find(|merge| merge.number.to_string() == number)
        .ok_or_else(|| fixture_error("no recorded merge"))
}

pub(super) fn answer(merge: &FirstParentMerge) -> Result<&'static str, ChangelogError> {
    let number = merge.number.to_string();
    GH_ANSWERS
        .iter()
        .find(|(recorded, _)| *recorded == number)
        .map(|(_, answer)| *answer)
        .ok_or_else(|| fixture_error("no recorded gh answer"))
}

/// The fixture release, version 0.1.0 on 2026-12-16, over `changes`.
pub(super) fn inputs(changes: Vec<ReleaseChange>) -> Result<ReleaseInputs, ChangelogError> {
    let version = ReleaseVersion::parse("0.1.0").ok_or_else(|| fixture_error("version"))?;
    let date = ReleaseDate::parse("2026-12-16").ok_or_else(|| fixture_error("date"))?;
    let from = CommitId::parse(&"a".repeat(40)).ok_or_else(|| fixture_error("from"))?;
    let to = CommitId::parse(&"b".repeat(40)).ok_or_else(|| fixture_error("to"))?;
    ReleaseInputs::new(version, date, ReleaseRange { from, to }, changes)
}

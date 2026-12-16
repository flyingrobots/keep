use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

use super::super::changelog_error::{ChangelogError, EnvironmentProblem};
use super::super::section::SectionKind;
use super::{ChangelogEdit, EDIT_CUTOFF, HeadOrigin, check, facts_from};

const AFTER_CUTOFF: &str = "2030-01-01T00:00:00Z";

fn environment(overrides: &[(&'static str, &str)]) -> BTreeMap<&'static str, OsString> {
    let mut variables: BTreeMap<&'static str, OsString> = [
        ("PR_BODY", "## Changelog\n\n- A change.\n"),
        ("CHANGED_PATHS", "src/lib.rs\nREADME.md\n"),
        ("HEAD_REF", "task/1-change"),
        ("PR_CREATED_AT", AFTER_CUTOFF),
        ("HEAD_REPO", "flyingrobots/keep"),
        ("BASE_REPO", "flyingrobots/keep"),
    ]
    .into_iter()
    .map(|(name, value)| (name, OsString::from(value)))
    .collect();
    for (name, value) in overrides {
        variables.insert(name, OsString::from(*value));
    }
    variables
}

fn run(overrides: &[(&'static str, &str)]) -> Result<super::CheckReport, ChangelogError> {
    let variables = environment(overrides);
    check(&facts_from(|name| variables.get(name).cloned())?)
}

#[test]
fn a_pull_request_that_edits_the_changelog_is_refused() {
    let refused = run(&[("CHANGED_PATHS", "src/lib.rs\nCHANGELOG.md\n")]);
    assert!(
        matches!(&refused, Err(ChangelogError::EditsChangelog { head_ref }) if head_ref == "task/1-change"),
        "{refused:?}"
    );
}

#[test]
fn a_pull_request_with_no_section_is_accepted() -> Result<(), ChangelogError> {
    let report = run(&[("PR_BODY", "## Problem\n\nText.\n")])?;
    assert_eq!(report.section, SectionKind::Missing);
    assert_eq!(report.changelog, ChangelogEdit::Untouched);
    Ok(())
}

#[test]
fn a_pull_request_with_an_empty_section_is_accepted() -> Result<(), ChangelogError> {
    let report = run(&[("PR_BODY", "## Changelog\n\n<!-- Optional. -->\n")])?;
    assert_eq!(report.section, SectionKind::Empty);
    assert_eq!(report.changelog, ChangelogEdit::Untouched);
    Ok(())
}

#[test]
fn a_pull_request_with_an_empty_description_is_accepted() -> Result<(), ChangelogError> {
    let report = run(&[("PR_BODY", "")])?;
    assert_eq!(report.section, SectionKind::Missing);
    Ok(())
}

#[test]
fn an_unreadable_section_is_reported_but_never_refused() -> Result<(), ChangelogError> {
    let report = run(&[("PR_BODY", "## Changelog\n\n```\nopen\n")])?;
    assert!(matches!(report.section, SectionKind::Malformed(_)));
    Ok(())
}

#[test]
fn a_changelog_named_file_elsewhere_is_not_the_changelog() -> Result<(), ChangelogError> {
    let report = run(&[("CHANGED_PATHS", "docs/CHANGELOG.md\nCHANGELOG.md.orig\n")])?;
    assert_eq!(report.changelog, ChangelogEdit::Untouched);
    Ok(())
}

#[test]
fn a_release_branch_in_the_base_repository_may_edit_the_changelog() -> Result<(), ChangelogError> {
    let report = run(&[
        ("CHANGED_PATHS", "CHANGELOG.md"),
        ("HEAD_REF", "release/0.1.0"),
    ])?;
    assert_eq!(report.changelog, ChangelogEdit::ExemptReleaseBranch);
    Ok(())
}

#[test]
fn a_release_branch_from_a_fork_is_not_exempt() {
    let refused = run(&[
        ("CHANGED_PATHS", "CHANGELOG.md"),
        ("HEAD_REF", "release/0.1.0"),
        ("HEAD_REPO", "someone/keep"),
    ]);
    assert!(matches!(
        refused,
        Err(ChangelogError::EditsChangelog { .. })
    ));
}

#[test]
fn a_pull_request_created_before_the_cutoff_keeps_its_edit() -> Result<(), ChangelogError> {
    let report = run(&[
        ("CHANGED_PATHS", "CHANGELOG.md"),
        ("PR_CREATED_AT", "2026-12-05T21:01:44Z"),
    ])?;
    assert_eq!(report.changelog, ChangelogEdit::ExemptCreatedBeforeCutoff);
    Ok(())
}

#[test]
fn a_pull_request_created_exactly_at_the_cutoff_is_refused() {
    let refused = run(&[
        ("CHANGED_PATHS", "CHANGELOG.md"),
        ("PR_CREATED_AT", EDIT_CUTOFF),
    ]);
    assert!(matches!(
        refused,
        Err(ChangelogError::EditsChangelog { .. })
    ));
}

#[test]
fn an_absent_or_non_unicode_variable_is_refused_by_name() {
    let mut variables = environment(&[]);
    variables.remove("CHANGED_PATHS");
    let absent = facts_from(|name| variables.get(name).cloned());
    assert!(matches!(
        absent,
        Err(ChangelogError::Environment {
            variable: "CHANGED_PATHS",
            problem: EnvironmentProblem::Absent
        })
    ));
    variables.insert("CHANGED_PATHS", OsString::from_vec(vec![0xff]));
    let encoded = facts_from(|name| variables.get(name).cloned());
    assert!(matches!(
        encoded,
        Err(ChangelogError::Environment {
            variable: "CHANGED_PATHS",
            problem: EnvironmentProblem::NotUnicode
        })
    ));
}

#[test]
fn a_malformed_creation_time_is_refused() {
    let refused = run(&[("PR_CREATED_AT", "2026-12-17")]);
    assert!(matches!(
        refused,
        Err(ChangelogError::InvalidValue {
            field: "PR_CREATED_AT",
            ..
        })
    ));
}

#[test]
fn an_empty_head_repository_is_a_fork() -> Result<(), ChangelogError> {
    let variables = environment(&[("HEAD_REPO", ""), ("BASE_REPO", "")]);
    let facts = facts_from(|name| variables.get(name).cloned())?;
    assert_eq!(facts.head_origin, HeadOrigin::Fork);
    Ok(())
}

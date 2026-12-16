//! Subprocess-level contract tests for `cargo xtask changelog`.

#![cfg(feature = "repository-tasks")]

use std::io;
use std::process::{Command, Output};

const RECORD: &str = "xtask/src/changelog/fixtures/release/release.golden.release-inputs";
const RELEASE_GOLDEN: &[u8] =
    include_bytes!("../src/changelog/fixtures/release/release.golden.txt");

fn check(changed_paths: &str, body: &str) -> Result<Output, io::Error> {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["changelog", "check"])
        .env_clear()
        .env("PR_BODY", body)
        .env("CHANGED_PATHS", changed_paths)
        .env("HEAD_REF", "task/1-change")
        .env("PR_CREATED_AT", "2030-01-01T00:00:00Z")
        .env("HEAD_REPO", "flyingrobots/keep")
        .env("BASE_REPO", "flyingrobots/keep")
        .output()
}

#[test]
fn a_changelog_edit_fails_the_check_with_its_refusal() -> Result<(), io::Error> {
    let output = check(
        "src/lib.rs\nCHANGELOG.md\n",
        "## Changelog\n\n- A change.\n",
    )?;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"Error: pull request from `task/1-change` edits CHANGELOG.md; describe the \
          change in the description's `## Changelog` section instead, because only \
          `cargo xtask changelog release` writes CHANGELOG.md\n"
    );
    Ok(())
}

#[test]
fn a_pull_request_without_a_section_passes_the_check() -> Result<(), io::Error> {
    let output = check("src/lib.rs\n", "## Problem\n\nText.\n")?;
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        b"PR Changelog: no `## Changelog` section; no entry\n\
          PR Changelog: CHANGELOG.md is untouched\n"
    );
    assert!(output.stderr.is_empty());
    Ok(())
}

#[test]
fn an_unreadable_section_passes_with_a_warning_annotation() -> Result<(), io::Error> {
    let output = check("src/lib.rs\n", "## Changelog\n\n```\nopen fence\n")?;
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        b"PR Changelog: an unreadable `## Changelog` section\n\
          ::warning title=PR Changelog::the `## Changelog` section has an unclosed code \
          fence; a release will refuse it until the description is fixed\n\
          PR Changelog: CHANGELOG.md is untouched\n"
    );
    Ok(())
}

#[test]
fn replaying_a_committed_record_prints_its_release_section() -> Result<(), io::Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["changelog", "replay", RECORD])
        .output()?;
    assert!(output.status.success());
    assert_eq!(output.stdout, RELEASE_GOLDEN);
    assert!(output.stderr.is_empty());
    Ok(())
}

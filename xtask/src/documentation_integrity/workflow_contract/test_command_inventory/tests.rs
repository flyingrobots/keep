//! This module owns the test-command inventory laws.
//!
//! Oracle: `pre_split_ci.yml` is the committed workflow at main
//! `7495d7a0747b51a2d1ae1dc3b3ec2fb7011007f3`, before the #460 job split. The
//! first law proves the reviewed table is exactly that workflow's commands;
//! the second binds the table to the committed workflow.

use super::super::super::error::DocumentationError;
use super::super::CI_PATH;
use super::reviewed_commands::CargoProfile;
use super::{ADDED_COMMANDS, Filesystem, REVIEWED_COMMANDS, admit, admit_commands, observe, parse};

const PRE_SPLIT_WORKFLOW: &str = include_str!("pre_split_ci.yml");
const COMMITTED_WORKFLOW: &str = include_str!("../../../../../.github/workflows/ci.yml");
const CASE_SENSITIVE_TEST: &str = concat!(
    "KEEP_TEST_SCRATCH_ROOT=\"$RUNNER_TEMP/keep-cs\" ",
    "KEEP_TEST_EXPECT_APFS_VARIANT=case-sensitive cargo test --all-features --locked",
);
const DEFAULT_RELEASE_TEST: &str =
    "cargo test --release --locked --features adapter-conformance,repository-tasks";

#[test]
fn the_reviewed_inventory_is_exactly_the_pre_split_workflow_commands()
-> Result<(), DocumentationError> {
    let document = parse(PRE_SPLIT_WORKFLOW)?;
    let mut observed: Vec<(&str, Filesystem)> = observe(&document)?
        .into_iter()
        .map(|seen| (seen.command, seen.filesystem))
        .collect();
    let mut reviewed: Vec<(&str, Filesystem)> = REVIEWED_COMMANDS
        .iter()
        .map(|row| (row.command, row.filesystem))
        .collect();
    observed.sort_unstable();
    reviewed.sort_unstable();

    assert_eq!(observed, reviewed);
    Ok(())
}

#[test]
fn the_pre_split_workflow_satisfies_the_inventory() {
    let result = admit_commands(PRE_SPLIT_WORKFLOW, REVIEWED_COMMANDS);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn the_committed_workflow_runs_every_reviewed_command_once_on_its_filesystem() {
    let result = admit(COMMITTED_WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn each_reviewed_profile_agrees_with_the_command_flags() {
    for row in REVIEWED_COMMANDS.iter().chain(ADDED_COMMANDS) {
        let release_flag =
            row.command.contains("--release") || row.command.contains("--profile release");
        match row.profile {
            CargoProfile::Release => assert!(release_flag, "{row:?} lacks a release flag"),
            CargoProfile::Development => assert!(!release_flag, "{row:?} selects release"),
            CargoProfile::ToolSelected => {}
        }
    }
}

#[test]
fn a_provisioned_campaign_that_may_skip_or_miss_its_root_is_refused() {
    let weakened = ADDED_COMMANDS.iter().flat_map(|row| {
        [
            " --required",
            " --uses TMPDIR",
            " --uses KEEP_TEST_SCRATCH_ROOT",
            " --ignored",
        ]
        .into_iter()
        .filter(|flag| row.command.contains(flag))
        .map(move |flag| (row, row.command.replace(flag, "")))
    });
    for (row, optional) in weakened {
        let workflow = COMMITTED_WORKFLOW.replace(
            &format!("        run: {}\n", row.command),
            &format!("        run: {optional}\n"),
        );

        assert_refusal(
            &admit(&workflow),
            row.command,
            row.filesystem,
            row.profile,
            "reviewed test command runs on its filesystem",
        );
    }
}

#[test]
fn a_dropped_case_sensitive_debug_suite_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        &format!("        run: {CASE_SENSITIVE_TEST}\n"),
        "        run: cargo build --all-features --locked\n",
    );

    assert_refusal(
        &admit(&workflow),
        CASE_SENSITIVE_TEST,
        Filesystem::CaseSensitiveApfs,
        CargoProfile::Development,
        "reviewed test command runs on its filesystem",
    );
}

#[test]
fn a_case_sensitive_suite_without_its_mounted_volume_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        "      - name: Mount case-sensitive APFS\n",
        "      - name: Mount case-sensitive APFS\n        if: false\n",
    );

    assert_refusal(
        &admit(&workflow),
        CASE_SENSITIVE_TEST,
        Filesystem::CaseSensitiveApfs,
        CargoProfile::Development,
        "reviewed test command runs on its filesystem",
    );
}

#[test]
fn a_default_apfs_release_suite_without_its_scratch_selection_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replacen(
        "      - name: Select default APFS for tests\n",
        "      - name: Select default APFS for tests\n        if: false\n",
        2,
    );

    assert_refusal(
        &admit(&workflow),
        "cargo run --quiet --locked --package xtask -- durability-crash-matrix",
        Filesystem::DefaultApfs,
        CargoProfile::Development,
        "reviewed test command runs on its filesystem",
    );
}

#[test]
fn a_release_suite_moved_to_another_runner_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        "    name: Native macOS storage (release)\n    runs-on: macos-15\n",
        "    name: Native macOS storage (release)\n    runs-on: macos-14\n",
    );

    assert_refusal(
        &admit(&workflow),
        "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
        Filesystem::MacosRunner,
        CargoProfile::Development,
        "reviewed test command runs on its filesystem",
    );
}

#[test]
fn a_repeated_reviewed_command_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        &format!("        run: {DEFAULT_RELEASE_TEST}\n"),
        &format!(
            "        run: {DEFAULT_RELEASE_TEST}\n\n      - name: Again\n        run: {DEFAULT_RELEASE_TEST}\n"
        ),
    );

    assert_refusal(
        &admit(&workflow),
        DEFAULT_RELEASE_TEST,
        Filesystem::DefaultApfs,
        CargoProfile::Release,
        "reviewed test command runs exactly once",
    );
}

#[test]
fn a_conditional_reviewed_step_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        &format!("        run: {DEFAULT_RELEASE_TEST}\n"),
        &format!("        if: false\n        run: {DEFAULT_RELEASE_TEST}\n"),
    );

    assert_refusal(
        &admit(&workflow),
        DEFAULT_RELEASE_TEST,
        Filesystem::DefaultApfs,
        CargoProfile::Release,
        "reviewed test command step fields are exactly name and run",
    );
}

#[test]
fn a_failure_tolerant_reviewed_job_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        "    name: Native macOS storage (release)\n",
        "    name: Native macOS storage (release)\n    continue-on-error: true\n",
    );

    assert_refusal(
        &admit(&workflow),
        "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
        Filesystem::MacosRunner,
        CargoProfile::Development,
        "reviewed test command job keys are name, runs-on, timeout-minutes and steps",
    );
}

fn assert_refusal(
    result: &Result<(), DocumentationError>,
    command: &str,
    filesystem: Filesystem,
    profile: CargoProfile,
    expected: &str,
) {
    let subject = format!(
        "`{command}` on {} in the {} profile",
        filesystem.label(),
        profile.label()
    );
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryContractAt {
                path: CI_PATH,
                subject: refused,
                requirement,
            }) if *refused == subject && *requirement == expected
        ),
        "expected `{expected}` at {subject}; observed {result:?}"
    );
}

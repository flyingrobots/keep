//! This module owns the build-cache step laws of the tool-install jobs.
//!
//! Oracle: the fixture's `debug-tests` job carries the reviewed cache step
//! exactly as the committed workflow does; each law changes one property the
//! admission record names and expects its precise refusal.

use super::super::super::tool_install::admit;
use super::{WORKFLOW, assert_job_refusal, assert_value_refusal};

const CACHE_ACTION: &str = "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
const KEY_LINE: &str = "          key: tests-debug-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Cargo.lock', 'rust-toolchain.toml') }}\n";

#[test]
fn a_drifted_cache_pin_is_refused() {
    let workflow = WORKFLOW.replace(
        CACHE_ACTION,
        "actions/cache@0123456789abcdef0123456789abcdef01234567",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.debug-tests.steps.uses",
        CACHE_ACTION,
        "actions/cache@0123456789abcdef0123456789abcdef01234567",
    );
}

#[test]
fn a_fallback_restore_key_is_refused() {
    let workflow = WORKFLOW.replace(
        KEY_LINE,
        &format!("{KEY_LINE}          restore-keys: tests-debug-\n"),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.debug-tests",
        "build cache inputs are exactly path and key",
    );
}

#[test]
fn a_key_without_the_lockfile_and_toolchain_hash_is_refused() {
    let workflow = WORKFLOW.replace(
        KEY_LINE,
        "          key: tests-debug-${{ runner.os }}-${{ runner.arch }}\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.debug-tests",
        "build cache key is a job label, the runner and the lockfile and toolchain hash",
    );
}

#[test]
fn a_key_without_a_job_label_is_refused() {
    let workflow = WORKFLOW.replace(
        KEY_LINE,
        "          key: -${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Cargo.lock', 'rust-toolchain.toml') }}\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.debug-tests",
        "build cache key is a job label, the runner and the lockfile and toolchain hash",
    );
}

#[test]
fn an_unreviewed_cached_path_is_refused() {
    let workflow = WORKFLOW.replace(
        "            target/\n",
        "            target/\n            ~/.cargo/bin/\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.debug-tests",
        "build cache paths are the reviewed registry and target paths",
    );
}

#[test]
fn a_conditional_cache_step_is_refused() {
    let workflow = WORKFLOW.replace(
        "      - name: Restore Rust build cache\n",
        "      - name: Restore Rust build cache\n        if: github.event_name == 'push'\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.debug-tests",
        "build cache step fields are exactly name, uses and with",
    );
}

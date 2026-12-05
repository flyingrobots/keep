//! This module owns the laws that a tool-install job carries only reviewed
//! job-level keys.
//!
//! Oracle: each law adds one key that the committed jobs do not use and names
//! the refused location from that key, independent of the contract's table.

use super::super::super::tool_install::admit;
use super::{RUNNER, assert_job_refusal, mutate_policy, mutate_quality};

const REVIEWED_KEYS: &str = "tool install job keys are exactly name, runs-on and steps";

/// Returns the runner line followed by `addition` as further job-level YAML.
fn runner_then(addition: &str) -> String {
    format!("{RUNNER}{addition}")
}

#[test]
fn quality_job_refuses_an_unreviewed_job_key() {
    let workflow = mutate_quality(RUNNER, &runner_then("    timeout-minutes: 30\n"));

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality.timeout-minutes",
        REVIEWED_KEYS,
    );
}

#[test]
fn dependency_policy_job_refuses_an_unreviewed_job_key() {
    let workflow = mutate_policy(RUNNER, &runner_then("    timeout-minutes: 30\n"));

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.timeout-minutes",
        REVIEWED_KEYS,
    );
}

#[test]
fn dependency_policy_job_refuses_a_dependency_on_another_job() {
    let workflow = mutate_policy(RUNNER, &runner_then("    needs: quality\n"));

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.needs",
        REVIEWED_KEYS,
    );
}

#[test]
fn quality_job_refuses_its_own_concurrency_group() {
    let workflow = mutate_quality(
        RUNNER,
        &runner_then("    concurrency:\n      group: quality\n      cancel-in-progress: true\n"),
    );

    assert_job_refusal(&admit(&workflow), "jobs.quality.concurrency", REVIEWED_KEYS);
}

#[test]
fn quality_job_refuses_a_deployment_environment() {
    let workflow = mutate_quality(RUNNER, &runner_then("    environment: production\n"));

    assert_job_refusal(&admit(&workflow), "jobs.quality.environment", REVIEWED_KEYS);
}

#[test]
fn dependency_policy_job_refuses_a_strategy() {
    let workflow = mutate_policy(
        RUNNER,
        &runner_then("    strategy:\n      matrix:\n        tool: [deny, audit]\n"),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.strategy",
        REVIEWED_KEYS,
    );
}

//! This module owns the job-level shape laws of each tool-install job.

use super::super::super::tool_install::admit;
use super::{
    RUNNER, WORKFLOW, assert_job_refusal, assert_value_refusal, mutate_policy, mutate_quality,
};

#[test]
fn job_environment_override_is_refused() {
    let workflow = mutate_quality(
        "    runs-on: ubuntu-latest\n",
        "    runs-on: ubuntu-latest\n    env:\n      CARGO_HOME: /tmp/elsewhere\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install job does not override step execution",
    );
}

#[test]
fn job_container_override_is_refused() {
    let workflow = mutate_policy(
        "    runs-on: ubuntu-latest\n",
        "    runs-on: ubuntu-latest\n    container: alpine:3\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "tool install job does not override step execution",
    );
}

#[test]
fn absent_tool_install_job_is_refused() {
    let workflow = WORKFLOW.replacen("  dependency-policy:\n", "  renamed-policy:\n", 1);

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "workflow defines the tool install job steps",
    );
}

#[test]
fn quality_job_refuses_an_unreviewed_runner() {
    let workflow = mutate_quality(RUNNER, "    runs-on: self-hosted\n");

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.runs-on",
        "ubuntu-latest",
        "self-hosted",
    );
}

#[test]
fn dependency_policy_job_refuses_an_unreviewed_runner() {
    let workflow = mutate_policy(RUNNER, "    runs-on: self-hosted\n");

    assert_value_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.runs-on",
        "ubuntu-latest",
        "self-hosted",
    );
}

#[test]
fn quality_job_refuses_its_own_permission_grant() {
    let workflow = mutate_quality(
        RUNNER,
        "    runs-on: ubuntu-latest\n    permissions: write-all\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.permissions",
        "absent",
        "write-all",
    );
}

#[test]
fn dependency_policy_job_refuses_its_own_permission_grant() {
    let workflow = mutate_policy(
        RUNNER,
        "    runs-on: ubuntu-latest\n    permissions: write-all\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.permissions",
        "absent",
        "write-all",
    );
}

#[test]
fn quality_job_refuses_a_permission_mapping() {
    let workflow = mutate_quality(
        RUNNER,
        "    runs-on: ubuntu-latest\n    permissions:\n      contents: write\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.permissions",
        "absent",
        "a non-scalar value",
    );
}

#[test]
fn quality_job_refuses_failure_tolerance() {
    let workflow = mutate_quality(
        RUNNER,
        "    runs-on: ubuntu-latest\n    continue-on-error: true\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.continue-on-error",
        "absent",
        "true",
    );
}

#[test]
fn dependency_policy_job_refuses_failure_tolerance() {
    let workflow = mutate_policy(
        RUNNER,
        "    runs-on: ubuntu-latest\n    continue-on-error: true\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.continue-on-error",
        "absent",
        "true",
    );
}

#[test]
fn quality_job_refuses_a_job_condition() {
    let workflow = mutate_quality(RUNNER, "    runs-on: ubuntu-latest\n    if: false\n");

    assert_value_refusal(&admit(&workflow), "jobs.quality.if", "absent", "false");
}

#[test]
fn dependency_policy_job_refuses_a_job_condition() {
    let workflow = mutate_policy(RUNNER, "    runs-on: ubuntu-latest\n    if: false\n");

    assert_value_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.if",
        "absent",
        "false",
    );
}

#[test]
fn quality_job_refuses_a_condition_written_as_an_expression() {
    let workflow = mutate_quality(
        RUNNER,
        "    runs-on: ubuntu-latest\n    if: ${{ github.event_name == 'push' }}\n",
    );

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.if",
        "absent",
        "${{ github.event_name == 'push' }}",
    );
}

#[test]
fn refused_job_key_with_no_value_is_reported_as_empty() {
    let workflow = mutate_quality(RUNNER, "    runs-on: ubuntu-latest\n    if:\n");

    assert_value_refusal(
        &admit(&workflow),
        "jobs.quality.if",
        "absent",
        "an empty value",
    );
}

#[test]
fn refused_job_key_with_an_integer_is_reported_as_that_integer() {
    let workflow = mutate_policy(RUNNER, "    runs-on: ubuntu-latest\n    if: 0\n");

    assert_value_refusal(
        &admit(&workflow),
        "jobs.dependency-policy.if",
        "absent",
        "0",
    );
}

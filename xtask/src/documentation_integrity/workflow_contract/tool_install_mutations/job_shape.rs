//! This module owns the job-level shape laws of each tool-install job.

use super::super::super::tool_install::admit;
use super::{WORKFLOW, assert_job_refusal, mutate_policy, mutate_quality};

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

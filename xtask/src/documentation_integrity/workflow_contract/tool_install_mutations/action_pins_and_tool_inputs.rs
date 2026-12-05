//! This module owns the action-pin and tool-input laws of each tool-install job.

use super::super::super::tool_install::admit;
use super::super::super::{CI_PATH, DocumentationError};
use super::{
    CHECKOUT_ACTION, DRIFTED_INSTALL_ACTION, INSTALL_ACTION, POLICY_TOOLS, VECTOR_TOOL,
    assert_job_refusal, mutate_policy, mutate_quality,
};

#[test]
fn quality_job_refuses_a_changed_install_action_pin() {
    let workflow = mutate_quality(INSTALL_ACTION, DRIFTED_INSTALL_ACTION);

    let result = admit(&workflow);

    assert!(
        matches!(
            &result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: "jobs.quality.steps.uses",
                expected: INSTALL_ACTION,
                observed: Some(observed),
            }) if observed == DRIFTED_INSTALL_ACTION
        ),
        "expected the quality install-action pin refusal; observed {result:?}"
    );
}

#[test]
fn dependency_policy_job_refuses_a_changed_install_action_pin() {
    let workflow = mutate_policy(INSTALL_ACTION, DRIFTED_INSTALL_ACTION);

    let result = admit(&workflow);

    assert!(
        matches!(
            &result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: "jobs.dependency-policy.steps.uses",
                expected: INSTALL_ACTION,
                observed: Some(observed),
            }) if observed == DRIFTED_INSTALL_ACTION
        ),
        "expected the dependency-policy install-action pin refusal; observed {result:?}"
    );
}

#[test]
fn quality_job_refuses_a_changed_vector_tool_version() {
    let workflow = mutate_quality(VECTOR_TOOL, "          tool: b3sum@1.8.6\n");

    let result = admit(&workflow);

    assert!(
        matches!(
            &result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: "jobs.quality.steps.with.tool",
                expected: "b3sum@1.8.5",
                observed: Some(observed),
            }) if observed == "b3sum@1.8.6"
        ),
        "expected the b3sum tool-input refusal; observed {result:?}"
    );
}

#[test]
fn dependency_policy_job_refuses_an_unversioned_tool_input() {
    let workflow = mutate_policy(
        POLICY_TOOLS,
        "          tool: cargo-deny,cargo-audit@0.22.0\n",
    );

    let result = admit(&workflow);

    assert!(
        matches!(
            &result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: "jobs.dependency-policy.steps.with.tool",
                expected: "cargo-deny@0.18.9,cargo-audit@0.22.0",
                observed: Some(observed),
            }) if observed == "cargo-deny,cargo-audit@0.22.0"
        ),
        "expected the dependency-policy tool-input refusal; observed {result:?}"
    );
}

#[test]
fn quality_job_refuses_an_additional_install_action_input() {
    let workflow = mutate_quality(
        VECTOR_TOOL,
        "          tool: b3sum@1.8.5\n          checksum: false\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install inputs are exactly the reviewed tool list",
    );
}

#[test]
fn dependency_policy_job_refuses_a_changed_install_fallback() {
    let workflow = mutate_policy(
        POLICY_TOOLS,
        "          tool: cargo-deny@0.18.9,cargo-audit@0.22.0\n          fallback: none\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "tool install inputs are exactly the reviewed tool list",
    );
}

#[test]
fn quality_job_refuses_a_changed_checkout_pin() {
    let drifted = "actions/checkout@0123456789abcdef0123456789abcdef01234567";
    let workflow = mutate_quality(CHECKOUT_ACTION, drifted);

    let result = admit(&workflow);

    assert!(
        matches!(
            &result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: "jobs.quality.steps.uses",
                expected: CHECKOUT_ACTION,
                observed: Some(observed),
            }) if observed == drifted
        ),
        "expected the quality checkout pin refusal; observed {result:?}"
    );
}

//! This module owns CI tool-install contract mutation regressions.

use super::super::tool_install::admit;
use super::super::{CI_PATH, DocumentationError};

const COMMITTED_WORKFLOW: &str = include_str!("../../../../.github/workflows/ci.yml");
const CHECKOUT_ACTION: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1";
const INSTALL_ACTION: &str = "taiki-e/install-action@893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e";
const DRIFTED_INSTALL_ACTION: &str =
    "taiki-e/install-action@0123456789abcdef0123456789abcdef01234567";
const VECTOR_TOOL: &str = "          tool: b3sum@1.8.5\n";
const POLICY_TOOLS: &str = "          tool: cargo-deny@0.18.9,cargo-audit@0.22.0\n";
const QUALITY_INSTALL_STEP: &str = concat!(
    "      - name: Install independent vector tool\n",
    "        uses: taiki-e/install-action@893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e # v2.90.10\n",
    "        with:\n",
    "          tool: b3sum@1.8.5\n",
);

// Oracle: the fixture restates the reviewed install steps of the committed CI
// workflow; `committed_workflow_satisfies_the_tool_install_contract` binds the
// contract to the committed file itself.
const WORKFLOW: &str = r"name: CI
jobs:
  quality:
    name: Rust quality gates
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install pinned toolchain
        run: rustup show
      - name: Install Linux syscall observation tool
        run: |
          sudo apt-get update
          sudo apt-get install --yes strace
          strace --version
      - name: Install independent vector tool
        uses: taiki-e/install-action@893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e # v2.90.10
        with:
          tool: b3sum@1.8.5
      - name: Test debug profile
        run: cargo test --workspace --all-features --locked
  dependency-policy:
    name: Dependency policy
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install pinned toolchain
        run: rustup show
      - name: Install dependency policy tools
        uses: taiki-e/install-action@893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e # v2.90.10
        with:
          tool: cargo-deny@0.18.9,cargo-audit@0.22.0
      - name: Check dependency policy
        run: cargo deny check
";

/// Splits the fixture into its quality and dependency-policy sections.
fn job_sections() -> (&'static str, &'static str) {
    let boundary = WORKFLOW
        .find("  dependency-policy:\n")
        .unwrap_or(WORKFLOW.len());
    WORKFLOW.split_at(boundary)
}

/// Replaces the first `from` inside the quality job only.
fn mutate_quality(from: &str, to: &str) -> String {
    let (quality, policy) = job_sections();
    assert!(quality.contains(from), "quality fixture lacks {from:?}");
    format!("{}{policy}", quality.replacen(from, to, 1))
}

/// Replaces the first `from` inside the dependency-policy job only.
fn mutate_policy(from: &str, to: &str) -> String {
    let (quality, policy) = job_sections();
    assert!(policy.contains(from), "policy fixture lacks {from:?}");
    format!("{quality}{}", policy.replacen(from, to, 1))
}

#[test]
fn reviewed_tool_install_steps_are_admitted() {
    let result = admit(WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn committed_workflow_satisfies_the_tool_install_contract() {
    let result = admit(COMMITTED_WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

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
fn guarded_tool_install_step_is_refused() {
    let workflow = mutate_quality(
        "        uses: taiki-e/install-action@",
        "        if: false\n        uses: taiki-e/install-action@",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install step fields are reviewed",
    );
}

#[test]
fn tool_install_step_environment_is_refused() {
    let workflow = mutate_policy(
        "        uses: taiki-e/install-action@",
        "        env:\n          CARGO_HOME: /tmp/elsewhere\n        uses: taiki-e/install-action@",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "tool install step fields are reviewed",
    );
}

#[test]
fn missing_tool_install_step_is_refused() {
    let workflow = mutate_quality(QUALITY_INSTALL_STEP, "");

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install action runs exactly once",
    );
}

#[test]
fn repeated_tool_install_step_is_refused() {
    let workflow = mutate_quality(QUALITY_INSTALL_STEP, &QUALITY_INSTALL_STEP.repeat(2));

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install action runs exactly once",
    );
}

#[test]
fn unreviewed_action_in_a_tool_install_job_is_refused() {
    let workflow = mutate_policy(
        "      - name: Check dependency policy\n",
        concat!(
            "      - name: Restore cache\n",
            "        uses: actions/cache@0123456789abcdef0123456789abcdef01234567\n",
            "      - name: Check dependency policy\n",
        ),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "job actions are reviewed",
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

#[test]
fn changed_package_install_command_is_refused() {
    let workflow = mutate_quality(
        "sudo apt-get install --yes strace\n",
        "sudo apt-get install --yes strace ltrace\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "run commands that install tools are reviewed",
    );
}

#[test]
fn unreviewed_cargo_install_command_is_refused() {
    let workflow = mutate_policy(
        "        run: cargo deny check\n",
        "        run: cargo install cargo-deny && cargo deny check\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "run commands that install tools are reviewed",
    );
}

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

fn assert_job_refusal(result: &Result<(), DocumentationError>, job: &str, expected: &str) {
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryContractAt {
                path: CI_PATH,
                subject,
                requirement,
            }) if subject == job && *requirement == expected
        ),
        "expected `{expected}` at `{job}`; observed {result:?}"
    );
}

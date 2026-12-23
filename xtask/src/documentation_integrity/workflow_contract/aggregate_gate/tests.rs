//! This module owns the aggregate-gate laws.
//!
//! Oracle: the committed workflow is admitted, and each mutation below is a
//! way the `Keep CI` gate could stop enforcing a mandatory job. A mutation is
//! a textual edit of the committed workflow; the contract under test reads the
//! parsed YAML, so it cannot be satisfied by matching the edited text.

use super::super::super::error::DocumentationError;
use super::super::CI_PATH;
use super::admit;

const COMMITTED_WORKFLOW: &str = include_str!("../../../../../.github/workflows/ci.yml");
const ALWAYS_CONDITION: &str = "    if: ${{ always() }}\n";
const ALL_SUCCESS_FILTER: &str = r#"'length > 0 and all(.[]; .result == "success")'"#;
const NEEDS_EXPRESSION: &str = "          NEEDS: ${{ toJSON(needs) }}\n";
const LAST_NEEDED_JOB: &str = "      - large-input-lane\n";
const GATE_HEADER: &str = "  keep-ci:\n";

const MANDATORY_JOBS: &[&str] = &[
    "quality",
    "debug-tests",
    "release-tests",
    "macos",
    "macos-release",
    "macos-case-sensitive",
    "macos-case-sensitive-recovery",
    "documentation",
    "fuzz-smoke",
    "dependency-policy",
    "large-input-lane",
    "filesystem-campaigns",
];

const UNNEEDED: &str = "Keep CI needs every other job of the workflow";
const ALWAYS: &str = "Keep CI runs with `if: ${{ always() }}`";
const ALL_SUCCESS: &str = "Keep CI fails unless a non-empty set of needed jobs all succeeded";

#[test]
fn the_committed_workflow_gates_on_every_other_job() {
    let result = admit(COMMITTED_WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn a_mandatory_job_removed_from_the_gate_needs_is_refused() {
    for job in MANDATORY_JOBS {
        let workflow = without(COMMITTED_WORKFLOW, &format!("      - {job}\n"));

        assert_refusal_at(&admit(&workflow), &format!("job `{job}`"), UNNEEDED);
    }
}

#[test]
fn a_new_job_left_out_of_the_gate_needs_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        GATE_HEADER,
        "  later-lane:\n    name: Later lane\n    runs-on: ubuntu-latest\n    steps:\n      - name: Run\n        run: \"true\"\n\n  keep-ci:\n",
    );

    assert_refusal_at(&admit(&workflow), "job `later-lane`", UNNEEDED);
}

#[test]
fn a_gate_without_always_is_refused() {
    let workflow = without(COMMITTED_WORKFLOW, ALWAYS_CONDITION);

    assert_refusal(&admit(&workflow), ALWAYS);
}

#[test]
fn a_gate_that_runs_only_after_upstream_success_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(ALWAYS_CONDITION, "    if: ${{ success() }}\n");

    assert_refusal(&admit(&workflow), ALWAYS);
}

#[test]
fn a_weakened_all_success_check_is_refused() {
    let weakenings = [
        r#"'length > 0 and any(.[]; .result == "success")'"#,
        r#"'all(.[]; .result == "success")'"#,
        r#"'length > 0 and all(.[]; .result != "failure")'"#,
        r#"'length > 0 and all(.[]; .result == "success" or .result == "skipped")'"#,
    ];
    for weakened in weakenings {
        let workflow = COMMITTED_WORKFLOW.replace(ALL_SUCCESS_FILTER, weakened);

        assert_refusal(&admit(&workflow), ALL_SUCCESS);
    }
}

#[test]
fn a_gate_check_whose_verdict_is_ignored_is_refused() {
    let check = format!("jq --exit-status {ALL_SUCCESS_FILTER} <<< \"$NEEDS\"");
    let mutations = [
        COMMITTED_WORKFLOW.replace(&check, &check.replace("--exit-status ", "")),
        COMMITTED_WORKFLOW.replace(&check, &format!("{check} || true")),
        COMMITTED_WORKFLOW.replace(&check, &format!("{check}\n          exit 0")),
        COMMITTED_WORKFLOW.replace("          set -euo pipefail\n", ""),
    ];
    for workflow in mutations {
        assert_refusal(&admit(&workflow), ALL_SUCCESS);
    }
}

#[test]
fn a_gate_that_reads_another_dependency_set_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        NEEDS_EXPRESSION,
        "          NEEDS: ${{ toJSON(needs.quality) }}\n",
    );

    assert_refusal(&admit(&workflow), ALL_SUCCESS);
}

#[test]
fn a_failure_tolerant_gate_is_refused() {
    let tolerant_job = COMMITTED_WORKFLOW.replace(
        "    name: Keep CI\n",
        "    name: Keep CI\n    continue-on-error: true\n",
    );
    let tolerant_step = COMMITTED_WORKFLOW.replace(
        "      - name: Require every needed job to have succeeded\n",
        "      - name: Require every needed job to have succeeded\n        continue-on-error: true\n",
    );

    assert_refusal(&admit(&tolerant_job), "Keep CI job keys are reviewed");
    assert_refusal(&admit(&tolerant_step), ALL_SUCCESS);
}

#[test]
fn a_failure_tolerant_mandatory_job_is_refused() {
    let workflow = COMMITTED_WORKFLOW.replace(
        "    name: Large-input release lane\n",
        "    name: Large-input release lane\n    continue-on-error: true\n",
    );

    assert_refusal_at(
        &admit(&workflow),
        "job `large-input-lane`",
        "a job Keep CI needs is failure-intolerant",
    );
}

#[test]
fn a_gate_needing_an_undefined_or_repeated_job_is_refused() {
    let undefined = COMMITTED_WORKFLOW.replace(
        LAST_NEEDED_JOB,
        "      - large-input-lane\n      - retired-lane\n",
    );
    let repeated = COMMITTED_WORKFLOW.replace(
        LAST_NEEDED_JOB,
        "      - large-input-lane\n      - quality\n",
    );
    let itself = COMMITTED_WORKFLOW.replace(
        LAST_NEEDED_JOB,
        "      - large-input-lane\n      - keep-ci\n",
    );

    let requirement = "Keep CI needs each other job of the workflow exactly once";
    assert_refusal_at(&admit(&undefined), "job `retired-lane`", requirement);
    assert_refusal_at(&admit(&repeated), "job `quality`", requirement);
    assert_refusal_at(&admit(&itself), "job `keep-ci`", requirement);
}

#[test]
fn a_gate_with_an_unlisted_dependency_set_is_refused() {
    let start = COMMITTED_WORKFLOW.find("    needs:\n").unwrap_or(0);
    let end = COMMITTED_WORKFLOW
        .find("    steps:\n      - name: Require")
        .unwrap_or(0);
    let needs = COMMITTED_WORKFLOW.get(start..end).unwrap_or_default();
    assert!(!needs.is_empty(), "the committed gate lists its needs");

    let scalar = COMMITTED_WORKFLOW.replace(needs, "    needs: quality\n");
    let absent = COMMITTED_WORKFLOW.replace(needs, "");

    let requirement = "Keep CI needs a list of job identifiers";
    assert_refusal(&admit(&scalar), requirement);
    assert_refusal(&admit(&absent), requirement);
}

#[test]
fn a_renamed_or_missing_gate_is_refused() {
    let renamed = COMMITTED_WORKFLOW.replace("    name: Keep CI\n", "    name: CI gate\n");
    let missing = COMMITTED_WORKFLOW.replace(GATE_HEADER, "  ci-gate:\n");

    assert_refusal(&admit(&renamed), "Keep CI job is named `Keep CI`");
    assert_refusal(&admit(&missing), "workflow defines the keep-ci job");
}

fn without(workflow: &str, line: &str) -> String {
    assert_eq!(
        workflow.matches(line).count(),
        1,
        "the committed workflow holds `{line}` once"
    );
    workflow.replace(line, "")
}

fn assert_refusal(result: &Result<(), DocumentationError>, expected: &str) {
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryContract {
                path: CI_PATH,
                requirement,
            }) if *requirement == expected
        ),
        "expected `{expected}`; observed {result:?}"
    );
}

fn assert_refusal_at(result: &Result<(), DocumentationError>, subject: &str, expected: &str) {
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryContractAt {
                path: CI_PATH,
                subject: refused,
                requirement,
            }) if refused == subject && *requirement == expected
        ),
        "expected `{expected}` at {subject}; observed {result:?}"
    );
}

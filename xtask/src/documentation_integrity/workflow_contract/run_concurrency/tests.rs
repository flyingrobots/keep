//! This module owns the run-concurrency laws.
//!
//! Oracle: the committed workflow is admitted, and each mutation below is a
//! way a newer run could cancel a `main` run before `Keep CI` reports. A
//! mutation is a textual edit of the committed workflow; the contract under
//! test reads the parsed YAML.

use super::super::super::error::DocumentationError;
use super::super::CI_PATH;
use super::admit;

const COMMITTED_WORKFLOW: &str = include_str!("../../../../../.github/workflows/ci.yml");
const REVIEWED_CANCELLATION: &str =
    "  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n";
const REVIEWED_GROUP: &str = "  group: ci-${{ github.workflow }}-${{ github.event_name == 'pull_request' && github.ref || github.sha }}\n";

const NEVER_CANCELS_MAIN: &str =
    "workflow cancels superseded pull request runs and never a run on main";
const GROUPED_PER_COMMIT: &str = "workflow groups pull request runs by ref and main runs by commit";
const REVIEWED_KEYS: &str = "workflow concurrency keys are reviewed";

#[test]
fn the_committed_workflow_never_cancels_a_run_on_main() {
    let result = admit(COMMITTED_WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn unconditional_cancellation_of_superseded_runs_is_refused() {
    let workflow = replaced(REVIEWED_CANCELLATION, "  cancel-in-progress: true\n");

    assert_refusal(&admit(&workflow), NEVER_CANCELS_MAIN);
}

#[test]
fn cancellation_keyed_on_anything_but_pull_request_events_is_refused() {
    let weakenings = [
        "  cancel-in-progress: ${{ github.event_name != 'pull_request' }}\n",
        "  cancel-in-progress: ${{ github.event_name == 'push' }}\n",
        "  cancel-in-progress: ${{ github.ref == 'refs/heads/main' }}\n",
    ];
    for weakening in weakenings {
        let workflow = replaced(REVIEWED_CANCELLATION, weakening);

        assert_refusal(&admit(&workflow), NEVER_CANCELS_MAIN);
    }
}

/// GitHub cancels a run still pending in its group when a newer run queues,
/// so `main` runs that share one group lose all but the newest pending run.
#[test]
fn main_runs_sharing_one_group_across_commits_are_refused() {
    let regroupings = [
        "  group: ci-${{ github.workflow }}-${{ github.ref }}\n",
        "  group: ci-${{ github.workflow }}\n",
        "  group: ci-${{ github.workflow }}-${{ github.head_ref || github.ref }}\n",
    ];
    for regrouping in regroupings {
        let workflow = replaced(REVIEWED_GROUP, regrouping);

        assert_refusal(&admit(&workflow), GROUPED_PER_COMMIT);
    }
}

#[test]
fn concurrency_without_the_reviewed_keys_is_refused() {
    let without_cancellation = replaced(REVIEWED_CANCELLATION, "");

    assert_refusal(&admit(&without_cancellation), REVIEWED_KEYS);
}

fn replaced(line: &str, replacement: &str) -> String {
    assert_eq!(
        COMMITTED_WORKFLOW.matches(line).count(),
        1,
        "the committed workflow holds `{line}` once"
    );
    COMMITTED_WORKFLOW.replace(line, replacement)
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

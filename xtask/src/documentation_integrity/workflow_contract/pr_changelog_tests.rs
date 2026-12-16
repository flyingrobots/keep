use yaml_rust2::YamlLoader;

use super::super::super::error::DocumentationError;
use super::{admit, ignores_description_edits};

const PR_CHANGELOG: &str = include_str!("../../../../.github/workflows/pr-changelog.yml");
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

fn requirement(workflow: &str) -> Option<&'static str> {
    match admit(workflow) {
        Err(DocumentationError::RepositoryContract { requirement, .. }) => Some(requirement),
        _ => None,
    }
}

fn ignores_edits(workflow: &str) -> bool {
    YamlLoader::load_from_str(workflow)
        .ok()
        .and_then(|documents| documents.first().map(ignores_description_edits))
        .unwrap_or(false)
}

#[test]
fn the_committed_pr_changelog_workflow_is_admitted() {
    assert!(admit(PR_CHANGELOG).is_ok());
    assert!(!ignores_edits(PR_CHANGELOG));
}

#[test]
fn the_rust_ci_workflow_never_runs_on_a_description_edit() {
    assert!(ignores_edits(CI));
    let listening = CI.replacen(
        "  pull_request:\n",
        "  pull_request:\n    types: [opened, edited, synchronize]\n",
        1,
    );
    assert_ne!(listening, CI);
    assert!(!ignores_edits(&listening));
    let target = CI.replacen(
        "  pull_request:\n",
        "  pull_request:\n  pull_request_target:\n",
        1,
    );
    assert!(!ignores_edits(&target));
    assert!(super::super::admit(CI).is_ok());
    for refused in [listening, target] {
        assert!(matches!(
            super::super::admit(&refused),
            Err(DocumentationError::RepositoryContract {
                requirement: "workflow does not run on pull request description edits",
                ..
            })
        ));
    }
}

#[test]
fn the_pr_changelog_workflow_must_listen_for_exactly_the_reviewed_activities() {
    for changed in [
        PR_CHANGELOG.replacen(
            "[opened, edited, reopened, synchronize]",
            "[opened, reopened, synchronize]",
            1,
        ),
        PR_CHANGELOG.replacen(
            "[opened, edited, reopened, synchronize]",
            "[opened, edited, reopened, synchronize, labeled]",
            1,
        ),
        PR_CHANGELOG.replacen(
            "on:\n  pull_request:\n",
            "on:\n  push:\n  pull_request:\n",
            1,
        ),
    ] {
        assert_ne!(changed, PR_CHANGELOG);
        assert_eq!(
            requirement(&changed),
            Some("workflow runs on pull_request opened, edited, reopened and synchronize only")
        );
    }
}

#[test]
fn the_pr_changelog_job_must_keep_its_name_and_stay_unguarded() {
    let renamed = PR_CHANGELOG.replacen(
        "name: PR Changelog\n    runs-on",
        "name: Changelog\n    runs-on",
        1,
    );
    assert_eq!(
        requirement(&renamed),
        Some("pr-changelog job is named PR Changelog")
    );
    let guarded = PR_CHANGELOG.replacen(
        "      - name: Check the pull request's changelog\n",
        "      - name: Check the pull request's changelog\n        continue-on-error: true\n",
        1,
    );
    assert_eq!(
        requirement(&guarded),
        Some("pr-changelog steps are unguarded and failure-intolerant")
    );
}

#[test]
fn the_description_never_reaches_shell_text() {
    let interpolated = PR_CHANGELOG.replacen(
        "          cargo xtask changelog check\n",
        "          echo \"${{ github.event.pull_request.body }}\"\n          cargo xtask changelog check\n",
        1,
    );
    assert_eq!(
        requirement(&interpolated),
        Some("pr-changelog run commands receive pull request values only through env")
    );
}

#[test]
fn the_check_must_follow_the_tooling_tests() {
    let untested = PR_CHANGELOG.replacen(
        "run: cargo test --locked --package xtask --bin xtask changelog",
        "run: cargo build --locked --package xtask",
        1,
    );
    assert_eq!(
        requirement(&untested),
        Some("pr-changelog tests the changelog tooling, then runs the check last in its step")
    );
}

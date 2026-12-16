//! This module owns the `PR Changelog` workflow contract: editing a pull
//! request description runs only the lightweight changelog check, never the
//! Rust CI workflow.
//!
//! `.github/workflows/pr-changelog.yml` must listen for exactly `opened`,
//! `edited`, `reopened` and `synchronize`, run one unguarded `PR Changelog`
//! job with read-only permissions, test the changelog tooling before it runs
//! `cargo xtask changelog check`, and pass every pull request value through
//! the environment rather than through shell text. The Rust CI workflow must
//! not list `edited` among its pull request types.

use yaml_rust2::{Yaml, YamlLoader};

use crate::repository_file::RepositoryRoot;

use super::super::error::DocumentationError;
use super::super::repository_text::{self, RepositoryText};
use super::mapping_has_exact_fields;

pub(super) const PR_CHANGELOG_PATH: &str = ".github/workflows/pr-changelog.yml";
const TRIGGER_TYPES: [&str; 4] = ["opened", "edited", "reopened", "synchronize"];
const JOB_NAME: &str = "PR Changelog";
const TEST_COMMAND: &str = "cargo test --locked --package xtask --bin xtask changelog";
const CHECK_COMMAND: &str = "cargo xtask changelog check";
const BODY_VARIABLE: &str = "${{ github.event.pull_request.body }}";

pub(super) fn check(
    repository_root: &RepositoryRoot,
) -> Result<RepositoryText, DocumentationError> {
    let workflow = repository_text::read(repository_root, PR_CHANGELOG_PATH)?;
    admit(workflow.as_str())?;
    workflow.verify(repository_root)?;
    Ok(workflow)
}

/// Whether a workflow's pull request trigger leaves out description edits.
pub(super) fn ignores_description_edits(document: &Yaml) -> bool {
    let types = &document["on"]["pull_request"]["types"];
    types.as_vec().is_none_or(|types| {
        types
            .iter()
            .all(|activity| activity.as_str() != Some("edited"))
    }) && document["on"]["pull_request_target"].is_badvalue()
}

pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    let documents = YamlLoader::load_from_str(workflow).map_err(|source| {
        DocumentationError::RepositoryYaml {
            path: PR_CHANGELOG_PATH,
            source,
        }
    })?;
    let [document] = documents.as_slice() else {
        return Err(contract("workflow contains exactly one YAML document"));
    };
    if !triggers_are_reviewed(document) {
        return Err(contract(
            "workflow runs on pull_request opened, edited, reopened and synchronize only",
        ));
    }
    let permissions = &document["permissions"];
    if !mapping_has_exact_fields(permissions, &["contents"])
        || permissions["contents"].as_str() != Some("read")
    {
        return Err(contract("workflow permissions are read-only"));
    }
    admit_job(&document["jobs"])
}

fn triggers_are_reviewed(document: &Yaml) -> bool {
    let triggers = &document["on"];
    let pull_request = &triggers["pull_request"];
    let types: Option<Vec<&str>> = pull_request["types"]
        .as_vec()
        .map(|types| types.iter().filter_map(Yaml::as_str).collect());
    mapping_has_exact_fields(triggers, &["pull_request"])
        && mapping_has_exact_fields(pull_request, &["types"])
        && types.as_deref() == Some(TRIGGER_TYPES.as_slice())
}

fn admit_job(jobs: &Yaml) -> Result<(), DocumentationError> {
    if !mapping_has_exact_fields(jobs, &["pr-changelog"]) {
        return Err(contract("workflow defines exactly the pr-changelog job"));
    }
    let job = &jobs["pr-changelog"];
    if job["name"].as_str() != Some(JOB_NAME) {
        return Err(contract("pr-changelog job is named PR Changelog"));
    }
    if !job["if"].is_badvalue() || !job["continue-on-error"].is_badvalue() {
        return Err(contract(
            "pr-changelog job is unguarded and failure-intolerant",
        ));
    }
    let steps = job["steps"]
        .as_vec()
        .ok_or_else(|| contract("pr-changelog job defines steps"))?;
    admit_steps(steps)
}

fn admit_steps(steps: &[Yaml]) -> Result<(), DocumentationError> {
    let unguarded = steps
        .iter()
        .all(|step| step["if"].is_badvalue() && step["continue-on-error"].is_badvalue());
    if !unguarded {
        return Err(contract(
            "pr-changelog steps are unguarded and failure-intolerant",
        ));
    }
    let runs: Vec<&str> = steps
        .iter()
        .filter_map(|step| step["run"].as_str())
        .collect();
    if runs.iter().any(|run| run.contains("${{")) {
        return Err(contract(
            "pr-changelog run commands receive pull request values only through env",
        ));
    }
    let test = runs.iter().position(|run| run.trim_end() == TEST_COMMAND);
    let check = runs
        .iter()
        .position(|run| run.lines().last() == Some(CHECK_COMMAND));
    if !matches!((test, check), (Some(test), Some(check)) if test < check) {
        return Err(contract(
            "pr-changelog tests the changelog tooling, then runs the check last in its step",
        ));
    }
    let body_from_env = steps
        .iter()
        .any(|step| step["env"]["PR_BODY"].as_str() == Some(BODY_VARIABLE));
    if !body_from_env {
        return Err(contract("pr-changelog passes the description as PR_BODY"));
    }
    Ok(())
}

const fn contract(requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContract {
        path: PR_CHANGELOG_PATH,
        requirement,
    }
}

#[cfg(test)]
#[path = "pr_changelog_tests.rs"]
mod tests;

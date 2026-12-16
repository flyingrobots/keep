//! This module owns the run-concurrency contract: which CI runs a newer run
//! may cancel.
//!
//! A newer push to a pull request supersedes the older run, so cancelling it
//! saves runner time without losing a verdict anyone needs. A push to `main`
//! is different: each commit on `main` must receive its own complete `Keep CI`
//! verdict, so a later merge must never cancel an earlier commit's run.
//!
//! Turning off `cancel-in-progress` alone does not achieve that: GitHub keeps
//! at most one pending run per group and cancels it when a newer run queues.
//! The contract therefore pins the group to the ref for pull-request runs and
//! to the commit for every other run, and pins cancellation to pull-request
//! runs only.

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::{CI_PATH, mapping_has_exact_fields};

const CONCURRENCY_KEYS: &[&str] = &["group", "cancel-in-progress"];
/// One group per pull-request ref, and one group per commit for `main` runs.
const GROUP: &str = "ci-${{ github.workflow }}-${{ github.event_name == 'pull_request' && github.ref || github.sha }}";
/// Cancels a superseded run only when the run belongs to a pull request.
const CANCEL_PULL_REQUEST_RUNS_ONLY: &str = "${{ github.event_name == 'pull_request' }}";

/// Admits the workflow when a newer run cancels only superseded pull-request
/// runs and never a run on `main`, in progress or pending.
pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    let document = parse(workflow)?;
    let concurrency = &document["concurrency"];
    if !mapping_has_exact_fields(concurrency, CONCURRENCY_KEYS) {
        return Err(contract("workflow concurrency keys are reviewed"));
    }
    if concurrency["group"].as_str() != Some(GROUP) {
        return Err(contract(
            "workflow groups pull request runs by ref and main runs by commit",
        ));
    }
    if concurrency["cancel-in-progress"].as_str() == Some(CANCEL_PULL_REQUEST_RUNS_ONLY) {
        Ok(())
    } else {
        Err(contract(
            "workflow cancels superseded pull request runs and never a run on main",
        ))
    }
}

fn parse(workflow: &str) -> Result<Yaml, DocumentationError> {
    let documents = YamlLoader::load_from_str(workflow).map_err(|source| {
        DocumentationError::RepositoryYaml {
            path: CI_PATH,
            source,
        }
    })?;
    match <[Yaml; 1]>::try_from(documents) {
        Ok([document]) => Ok(document),
        Err(_) => Err(contract("workflow contains exactly one YAML document")),
    }
}

const fn contract(requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContract {
        path: CI_PATH,
        requirement,
    }
}

#[cfg(test)]
#[path = "run_concurrency/tests.rs"]
mod tests;

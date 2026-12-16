//! This module owns the run-concurrency contract: which CI runs a newer run
//! may cancel.
//!
//! A newer push to a pull request supersedes the older run, so cancelling it
//! saves runner time without losing a verdict anyone needs. A push to `main`
//! is different: each commit on `main` must receive its own complete `Keep CI`
//! verdict, so a later merge must never cancel an earlier commit's run. The
//! contract therefore pins the group to the workflow and ref, and pins
//! cancellation to pull-request runs only.

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::{CI_PATH, mapping_has_exact_fields};

const CONCURRENCY_KEYS: &[&str] = &["group", "cancel-in-progress"];
const GROUP: &str = "ci-${{ github.workflow }}-${{ github.ref }}";
/// Cancels a superseded run only when the run belongs to a pull request.
const CANCEL_PULL_REQUEST_RUNS_ONLY: &str = "${{ github.event_name == 'pull_request' }}";

/// Admits the workflow when a newer run cancels only superseded pull-request
/// runs and never a run on `main`.
pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    let document = parse(workflow)?;
    let concurrency = &document["concurrency"];
    if !mapping_has_exact_fields(concurrency, CONCURRENCY_KEYS)
        || concurrency["group"].as_str() != Some(GROUP)
    {
        return Err(contract("workflow concurrency group is reviewed"));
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

//! This module owns the aggregate-gate contract: the `keep-ci` job, named
//! `Keep CI`, that the `main` ruleset requires (#465).
//!
//! GitHub counts a skipped check as passing, including a job skipped because
//! a job it needs failed, so the ruleset requires this one job instead of the
//! others and the job inspects every dependency's result itself. The contract
//! refuses a workflow in which another job is missing from the gate's `needs`,
//! the gate can be skipped after an upstream failure or cancellation, or its
//! check is anything but the reviewed all-success check. Jobs can then be
//! added, split or renamed without a ruleset change, and a job left out of the
//! gate fails here rather than going unenforced.

use yaml_rust2::{Yaml, YamlLoader};

use super::super::error::DocumentationError;
use super::{CI_PATH, mapping_has_exact_fields};

const GATE_JOB: &str = "keep-ci";
const GATE_NAME: &str = "Keep CI";
const GATE_RUNNER: &str = "ubuntu-latest";
const GATE_TIMEOUT_MINUTES: i64 = 5;
/// The only condition under which the gate also runs after an upstream job
/// failed, was cancelled or was skipped.
const GATE_CONDITION: &str = "${{ always() }}";
const GATE_JOB_KEYS: &[&str] = &["name", "runs-on", "timeout-minutes", "if", "needs", "steps"];
const CHECK_STEP_KEYS: &[&str] = &["name", "env", "run"];
const CHECK_STEP_NAME: &str = "Require every needed job to have succeeded";
const NEEDS_VARIABLE: &str = "NEEDS";
const NEEDS_EXPRESSION: &str = "${{ toJSON(needs) }}";
/// The reviewed check: print each result, then fail unless the set of needed
/// jobs is non-empty and every result is `success`.
const ALL_SUCCESS_CHECK: &str = concat!(
    "set -euo pipefail\n",
    "jq --raw-output 'to_entries[] | \"\\(.key): \\(.value.result)\"' <<< \"$NEEDS\"\n",
    "jq --exit-status 'length > 0 and all(.[]; .result == \"success\")' <<< \"$NEEDS\"",
);

/// Admits the workflow when `Keep CI` always runs, needs every other job once,
/// and fails unless every one of them succeeded.
pub(super) fn admit(workflow: &str) -> Result<(), DocumentationError> {
    let document = parse(workflow)?;
    let Some(jobs) = document["jobs"].as_hash() else {
        return Err(contract("workflow defines jobs"));
    };
    let gate = &document["jobs"][GATE_JOB];
    if gate.as_hash().is_none() {
        return Err(contract("workflow defines the keep-ci job"));
    }
    admit_shape(gate)?;
    admit_needs(jobs, gate)?;
    admit_check(gate)
}

fn admit_shape(gate: &Yaml) -> Result<(), DocumentationError> {
    if gate["name"].as_str() != Some(GATE_NAME) {
        return Err(contract("Keep CI job is named `Keep CI`"));
    }
    if gate["if"].as_str() != Some(GATE_CONDITION) {
        return Err(contract("Keep CI runs with `if: ${{ always() }}`"));
    }
    let shaped = mapping_has_exact_fields(gate, GATE_JOB_KEYS)
        && gate["runs-on"].as_str() == Some(GATE_RUNNER)
        && gate["timeout-minutes"].as_i64() == Some(GATE_TIMEOUT_MINUTES);
    if gate["needs"].as_vec().is_none() {
        return Err(contract("Keep CI needs a list of job identifiers"));
    }
    if shaped {
        Ok(())
    } else {
        Err(contract("Keep CI job keys are reviewed"))
    }
}

/// Requires the gate's `needs` to be exactly the other jobs, each once, and
/// each of those jobs to fail the run when it fails.
fn admit_needs(jobs: &yaml_rust2::yaml::Hash, gate: &Yaml) -> Result<(), DocumentationError> {
    let needs = gate["needs"].as_vec().map_or(&[][..], Vec::as_slice);
    let mut needed: Vec<&str> = Vec::new();
    for need in needs {
        let Some(need) = need.as_str() else {
            return Err(contract("Keep CI needs a list of job identifiers"));
        };
        let defined = need != GATE_JOB && jobs.contains_key(&Yaml::String(need.to_owned()));
        if !defined || needed.contains(&need) {
            return Err(refuse(
                need,
                "Keep CI needs each other job of the workflow exactly once",
            ));
        }
        needed.push(need);
    }
    for (job, definition) in jobs {
        let Some(job) = job.as_str() else {
            return Err(contract("workflow job identifiers are strings"));
        };
        if job == GATE_JOB {
            continue;
        }
        if !needed.contains(&job) {
            return Err(refuse(job, "Keep CI needs every other job of the workflow"));
        }
        if !definition["continue-on-error"].is_badvalue() {
            return Err(refuse(job, "a job Keep CI needs is failure-intolerant"));
        }
    }
    Ok(())
}

/// Requires the gate's single step to be the reviewed all-success check over
/// the whole `needs` context.
fn admit_check(gate: &Yaml) -> Result<(), DocumentationError> {
    let steps = gate["steps"].as_vec().map_or(&[][..], Vec::as_slice);
    let [step] = steps else {
        return Err(contract("Keep CI has exactly one step"));
    };
    let env = &step["env"];
    let reviewed = mapping_has_exact_fields(step, CHECK_STEP_KEYS)
        && step["name"].as_str() == Some(CHECK_STEP_NAME)
        && mapping_has_exact_fields(env, &[NEEDS_VARIABLE])
        && env[NEEDS_VARIABLE].as_str() == Some(NEEDS_EXPRESSION)
        && step["run"].as_str().map(|run| run.trim_end_matches('\n')) == Some(ALL_SUCCESS_CHECK);
    if reviewed {
        Ok(())
    } else {
        Err(contract(
            "Keep CI fails unless a non-empty set of needed jobs all succeeded",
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

fn refuse(job: &str, requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContractAt {
        path: CI_PATH,
        subject: format!("job `{job}`"),
        requirement,
    }
}

const fn contract(requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContract {
        path: CI_PATH,
        requirement,
    }
}

#[cfg(test)]
#[path = "aggregate_gate/tests.rs"]
mod tests;

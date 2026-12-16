//! Repository configuration evidence for the large-input lane: the CI job
//! that runs `tests/large_input_lane.rs` in release, its enforced deadlines,
//! and the cargo target that makes the lane's one switch select it.
//!
//! Static/API subject. These laws establish that the workflow declares the
//! lane with its budget and that the manifest gates the target behind the
//! feature. They do not establish that any lane law passed; the job's own
//! run on a pull request is that evidence.

#![cfg(feature = "repository-tasks")]

use std::error::Error;

use yaml_rust2::{Yaml, YamlLoader};

const CI_WORKFLOW: &str = include_str!("../../.github/workflows/ci.yml");
const MANIFEST: &str = include_str!("../../Cargo.toml");

const JOB_KEY: &str = "large-input-lane";
const JOB_NAME: &str = "Large-input release lane";
const JOB_TIMEOUT_MINUTES: i64 = 20;
const LANE_STEP_TIMEOUT_MINUTES: i64 = 5;
const BUILD_COMMAND: &str =
    "cargo test --release --locked --features large-input-lane --test large_input_lane --no-run";
const LANE_COMMAND: &str = "/usr/bin/time --verbose cargo test --release --locked --features large-input-lane --test large_input_lane -- --test-threads=1";
const MANIFEST_TARGET: &str =
    "[[test]]\nname = \"large_input_lane\"\nrequired-features = [\"large-input-lane\"]\n";
const MANIFEST_FEATURE: &str = "\nlarge-input-lane = []\n";

fn workflow() -> Result<Yaml, Box<dyn Error>> {
    let mut documents = YamlLoader::load_from_str(CI_WORKFLOW)?;
    if documents.len() != 1 {
        return Err("the workflow is not exactly one YAML document".into());
    }
    documents
        .pop()
        .ok_or_else(|| "the workflow is empty".into())
}

fn lane_steps(job: &Yaml) -> Result<&[Yaml], Box<dyn Error>> {
    job["steps"]
        .as_vec()
        .map(Vec::as_slice)
        .ok_or_else(|| "the lane job has no steps".into())
}

fn runs(steps: &[Yaml], command: &str) -> Vec<Yaml> {
    steps
        .iter()
        .filter(|step| step["run"].as_str().map(str::trim) == Some(command))
        .cloned()
        .collect()
}

#[test]
fn the_lane_job_runs_unguarded_on_ubuntu_under_its_job_deadline() -> Result<(), Box<dyn Error>> {
    let workflow = workflow()?;
    let job = &workflow["jobs"][JOB_KEY];
    assert_eq!(job["name"].as_str(), Some(JOB_NAME));
    assert_eq!(job["runs-on"].as_str(), Some("ubuntu-latest"));
    assert_eq!(job["timeout-minutes"].as_i64(), Some(JOB_TIMEOUT_MINUTES));
    for unreviewed in [
        "if",
        "continue-on-error",
        "strategy",
        "needs",
        "env",
        "defaults",
    ] {
        assert!(
            job[unreviewed].is_badvalue(),
            "the lane job declares `{unreviewed}`"
        );
    }
    Ok(())
}

#[test]
fn the_lane_job_builds_then_runs_the_lane_once_in_release_under_its_step_deadline()
-> Result<(), Box<dyn Error>> {
    let workflow = workflow()?;
    let steps = lane_steps(&workflow["jobs"][JOB_KEY])?;
    assert_eq!(
        runs(steps, BUILD_COMMAND).len(),
        1,
        "the lane is not built once"
    );
    let lane = runs(steps, LANE_COMMAND);
    let [step] = lane.as_slice() else {
        return Err(format!("the lane runs {} times, not once", lane.len()).into());
    };
    assert_eq!(
        step["timeout-minutes"].as_i64(),
        Some(LANE_STEP_TIMEOUT_MINUTES)
    );
    assert!(step["if"].is_badvalue(), "the lane step is guarded");
    assert!(
        step["continue-on-error"].is_badvalue(),
        "the lane step tolerates failure"
    );
    let build_position = steps
        .iter()
        .position(|candidate| candidate["run"].as_str().map(str::trim) == Some(BUILD_COMMAND));
    let lane_position = steps
        .iter()
        .position(|candidate| candidate["run"].as_str().map(str::trim) == Some(LANE_COMMAND));
    assert!(
        build_position < lane_position,
        "the lane runs before it is built, so its deadline would include compilation"
    );
    Ok(())
}

#[test]
fn the_lane_target_exists_only_with_its_feature() {
    assert_eq!(MANIFEST.matches(MANIFEST_TARGET).count(), 1);
    assert_eq!(MANIFEST.matches(MANIFEST_FEATURE).count(), 1);
}

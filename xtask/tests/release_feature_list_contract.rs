//! Repository configuration evidence for the release test steps' feature
//! lists: the `Rust quality gates` and `Native macOS storage` release steps
//! name every workspace feature except `keep/large-input-lane`, which only
//! the `Large-input release lane` job runs.
//!
//! Static/API subject. The expected lists are derived from the committed
//! manifests, so adding a feature without testing it, or letting the lane
//! back into those steps, fails here.

#![cfg(feature = "repository-tasks")]

use std::collections::BTreeSet;
use std::error::Error;

use yaml_rust2::YamlLoader;

const CI_WORKFLOW: &str = include_str!("../../.github/workflows/ci.yml");
const ROOT_MANIFEST: &str = include_str!("../../Cargo.toml");
const MEMBER_MANIFESTS: [&str; 4] = [
    ROOT_MANIFEST,
    include_str!("../../benchmark/Cargo.toml"),
    include_str!("../../repository-process-spawn/Cargo.toml"),
    include_str!("../../xtask/Cargo.toml"),
];
const MEMBERS: &str = "members = [\".\", \"benchmark\", \"repository-process-spawn\", \"xtask\"]";
const LANE_FEATURE: &str = "large-input-lane";
const ROOT_PACKAGE: &str = "keep";

/// The value of the first `name = "..."` line: the `[package]` name, which
/// every member manifest declares first.
fn package_name(manifest: &str) -> Result<&str, Box<dyn Error>> {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or_else(|| "a member manifest has no package name".into())
}

/// The feature names declared at column zero inside `[features]`, without
/// `default`, which cargo enables without being named.
fn declared_features(manifest: &str) -> BTreeSet<&str> {
    manifest
        .lines()
        .skip_while(|line| *line != "[features]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once(" = ").map(|(name, _)| name))
        .filter(|name| !name.is_empty() && !name.starts_with([' ', '#', '"']))
        .filter(|name| *name != "default")
        .collect()
}

fn release_features(job: &str, step: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let documents = YamlLoader::load_from_str(CI_WORKFLOW)?;
    let workflow = documents.first().ok_or("the workflow is empty")?;
    let steps = workflow["jobs"][job]["steps"]
        .as_vec()
        .ok_or_else(|| format!("job {job} has no steps"))?;
    let run = steps
        .iter()
        .find(|candidate| candidate["name"].as_str() == Some(step))
        .and_then(|found| found["run"].as_str())
        .ok_or_else(|| format!("job {job} has no `{step}` run step"))?;
    if run.contains("--all-features") {
        return Err(format!("`{step}` enables every feature, the lane's included").into());
    }
    let list = run
        .split_whitespace()
        .skip_while(|word| *word != "--features")
        .nth(1)
        .ok_or_else(|| format!("`{step}` names no feature list"))?;
    Ok(list.split(',').map(str::to_owned).collect())
}

#[test]
fn the_quality_release_step_tests_every_workspace_feature_but_the_lane()
-> Result<(), Box<dyn Error>> {
    assert!(
        ROOT_MANIFEST.contains(MEMBERS),
        "the workspace members changed: add their manifests here"
    );
    let mut expected = BTreeSet::new();
    for manifest in MEMBER_MANIFESTS {
        let package = package_name(manifest)?;
        for feature in declared_features(manifest) {
            if !(package == ROOT_PACKAGE && feature == LANE_FEATURE) {
                expected.insert(format!("{package}/{feature}"));
            }
        }
    }
    assert_eq!(
        release_features("quality", "Test release profile")?,
        expected
    );
    Ok(())
}

#[test]
fn the_macos_release_step_tests_every_keep_feature_but_the_lane() -> Result<(), Box<dyn Error>> {
    let expected = declared_features(ROOT_MANIFEST)
        .into_iter()
        .filter(|feature| *feature != LANE_FEATURE)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        release_features("macos", "Test release profile on default APFS")?,
        expected
    );
    Ok(())
}

#[test]
fn the_manifest_feature_reader_reads_inline_and_multiline_features_only() {
    let manifest = "[package]\nname = \"p\"\n\n[features]\ndefault = [\"b\"]\n# a = []\na = []\n\
                    b = [\n    \"dep:c\",\n    \"a\",\n]\n\n[dependencies]\nc = \"1\"\n";
    assert_eq!(declared_features(manifest), BTreeSet::from(["a", "b"]));
}

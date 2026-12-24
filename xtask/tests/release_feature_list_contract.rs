//! Repository configuration evidence for the release test steps' feature
//! lists: the `Rust release tests` and `Native macOS storage (release)` release steps
//! name every workspace feature except `keep/large-input-lane`, which only
//! the `Large-input release lane` job runs.
//!
//! Static/API subject. The expected lists are derived from the committed
//! manifests, parsed as TOML so spacing, quoting and comments cannot hide a
//! feature, so adding a feature without testing it, or letting the lane
//! back into those steps, fails here.

#![cfg(feature = "repository-tasks")]

use std::collections::BTreeSet;
use std::error::Error;

use toml::{Table, Value};
use yaml_rust2::YamlLoader;

const CI_WORKFLOW: &str = include_str!("../../.github/workflows/ci.yml");
const ROOT_MANIFEST: &str = include_str!("../../Cargo.toml");
/// Each workspace member's path and committed manifest.
const MEMBER_MANIFESTS: [(&str, &str); 6] = [
    (".", ROOT_MANIFEST),
    ("benchmark", include_str!("../../benchmark/Cargo.toml")),
    (
        "ext4-feature-request",
        include_str!("../../ext4-feature-request/Cargo.toml"),
    ),
    (
        "repository-process-spawn",
        include_str!("../../repository-process-spawn/Cargo.toml"),
    ),
    (
        "working-memory-meter",
        include_str!("../../working-memory-meter/Cargo.toml"),
    ),
    ("xtask", include_str!("../../xtask/Cargo.toml")),
];
const LANE_FEATURE: &str = "large-input-lane";
const ROOT_PACKAGE: &str = "keep";

fn parse(manifest: &str) -> Result<Table, toml::de::Error> {
    manifest.parse::<Table>()
}

fn package_name(manifest: &str) -> Result<String, Box<dyn Error>> {
    parse(manifest)?
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "a member manifest has no package name".into())
}

/// Every key of `[features]` except `default`, which cargo enables without
/// being named.
fn declared_features(manifest: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let parsed = parse(manifest)?;
    let Some(features) = parsed.get("features") else {
        return Ok(BTreeSet::new());
    };
    let features = features.as_table().ok_or("`features` is not a table")?;
    Ok(features
        .keys()
        .filter(|name| name.as_str() != "default")
        .cloned()
        .collect())
}

fn workspace_members() -> Result<Vec<String>, Box<dyn Error>> {
    parse(ROOT_MANIFEST)?
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(Value::as_array)
        .ok_or("the root manifest names no workspace members")?
        .iter()
        .map(|member| {
            member
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "a workspace member is not a path".into())
        })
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
    requested_features(run).map_err(|error| format!("`{step}`: {error}").into())
}

/// The union of every feature a cargo command line enables: each
/// `--features`/`-F` argument in its spaced, `=` or attached form, so a
/// later argument cannot add a feature the check does not see. Refuses
/// `--all-features`, a feature flag with no value, and a command that names
/// no feature at all.
fn requested_features(run: &str) -> Result<BTreeSet<String>, String> {
    let mut requested = BTreeSet::new();
    let mut words = run.split_whitespace();
    while let Some(word) = words.next() {
        if word == "--all-features" {
            return Err("it enables every feature, the lane's included".to_owned());
        }
        let list = if word == "--features" || word == "-F" {
            words.next().ok_or("a feature flag has no value")?
        } else if let Some(list) = word.strip_prefix("--features=") {
            list
        } else if let Some(list) = word.strip_prefix("-F").filter(|list| !list.is_empty()) {
            list.strip_prefix('=').unwrap_or(list)
        } else {
            continue;
        };
        requested.extend(
            list.split(',')
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
        );
    }
    if requested.is_empty() {
        return Err("it names no feature list".to_owned());
    }
    Ok(requested)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn every_feature_argument_of_a_step_counts() {
    assert_eq!(
        requested_features("cargo test --features a,b --features c -F d --features=e -Ff"),
        Ok(set(&["a", "b", "c", "d", "e", "f"]))
    );
    assert_eq!(
        requested_features("cargo test --features a --release --features large-input-lane"),
        Ok(set(&["a", "large-input-lane"]))
    );
}

#[test]
fn a_step_enabling_every_feature_or_none_is_refused() {
    for run in [
        "cargo test --features a --all-features",
        "cargo test --release",
        "cargo test --features",
    ] {
        assert!(requested_features(run).is_err(), "{run} was admitted");
    }
}

#[test]
fn the_quality_release_step_tests_every_workspace_feature_but_the_lane()
-> Result<(), Box<dyn Error>> {
    let paths: Vec<&str> = MEMBER_MANIFESTS.iter().map(|(path, _)| *path).collect();
    assert_eq!(
        workspace_members()?,
        paths,
        "the workspace members changed: add their manifests here"
    );
    let mut expected = BTreeSet::new();
    for (_, manifest) in MEMBER_MANIFESTS {
        let package = package_name(manifest)?;
        for feature in declared_features(manifest)? {
            if !(package == ROOT_PACKAGE && feature == LANE_FEATURE) {
                expected.insert(format!("{package}/{feature}"));
            }
        }
    }
    assert_eq!(
        release_features("release-tests", "Test release profile")?,
        expected
    );
    Ok(())
}

#[test]
fn the_macos_release_step_tests_every_keep_feature_but_the_lane() -> Result<(), Box<dyn Error>> {
    let mut expected = declared_features(ROOT_MANIFEST)?;
    expected.remove(LANE_FEATURE);
    assert_eq!(
        release_features("macos-release", "Test release profile on default APFS")?,
        expected
    );
    Ok(())
}

#[test]
fn the_manifest_feature_reader_reads_inline_and_multiline_features_only()
-> Result<(), Box<dyn Error>> {
    let manifest = "[package]\nname = \"p\"\n\n[features]\ndefault = [\"b\"]\n# a = []\na = []\n\
                    b = [\n    \"dep:c\",\n    \"a\",\n]\n\n[dependencies]\nc = \"1\"\n";
    assert_eq!(
        declared_features(manifest)?,
        BTreeSet::from(["a".to_owned(), "b".to_owned()])
    );
    Ok(())
}

#[test]
fn the_manifest_feature_reader_reads_features_however_they_are_spaced() -> Result<(), Box<dyn Error>>
{
    let manifest = "[package]\nname = \"p\"\n\n[features]\na=[]\n\"b\"   =   []\nc = [] # d = []\n";
    assert_eq!(
        declared_features(manifest)?,
        BTreeSet::from(["a".to_owned(), "b".to_owned(), "c".to_owned()])
    );
    Ok(())
}

//! Repository configuration evidence for the release test steps' feature
//! lists: the `Rust quality gates` and `Native macOS storage` release steps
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
const MEMBER_MANIFESTS: [(&str, &str); 4] = [
    (".", ROOT_MANIFEST),
    ("benchmark", include_str!("../../benchmark/Cargo.toml")),
    (
        "repository-process-spawn",
        include_str!("../../repository-process-spawn/Cargo.toml"),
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
        release_features("quality", "Test release profile")?,
        expected
    );
    Ok(())
}

#[test]
fn the_macos_release_step_tests_every_keep_feature_but_the_lane() -> Result<(), Box<dyn Error>> {
    let mut expected = declared_features(ROOT_MANIFEST)?;
    expected.remove(LANE_FEATURE);
    assert_eq!(
        release_features("macos", "Test release profile on default APFS")?,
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

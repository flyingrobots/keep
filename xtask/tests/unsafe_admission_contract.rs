//! Structural policy laws for Keep's unsafe admissions.
//!
//! Subject: static/API restriction. `docs/Rust Standards.md` admits exactly
//! three crates that may use `unsafe`: `ext4-feature-request`,
//! `repository-process-spawn` and the dev-only `working-memory-meter`.
//!
//! The compiler enforces the rest. The workspace lint table sets
//! `unsafe_code = "forbid"`, and a forbidden lint cannot be lowered by any
//! `allow`, `expect` or `cfg_attr` in source, so a member that inherits the
//! workspace lints cannot compile `unsafe` code. These laws check what the
//! compiler cannot:
//!
//! - every workspace member inherits the workspace lints, except the three
//!   admitted crates, which copy every workspace lint except `unsafe_code`;
//! - every member of the separate `fuzz` workspace forbids `unsafe_code`;
//! - no package depends on the meter outside a dev-dependency.
//!
//! Members come from `cargo metadata` (`workspace_members`), so a crate that
//! Cargo makes a member implicitly, through an in-workspace path dependency,
//! is checked like a listed one. Manifests are parsed as TOML values with
//! the admitted `toml` dev-dependency, so spelling, quoting and comments
//! cannot satisfy or evade a law.
//!
//! Oracle: the written admission list (class 1).
//!
//! Size class: medium (reads the checkout and runs `cargo metadata`).
#![cfg(feature = "repository-json-fuzz")]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use toml::Table;

const ADMITTED: [&str; 3] = [
    "ext4-feature-request",
    "repository-process-spawn",
    "working-memory-meter",
];
const METER: &str = "working-memory-meter";

type Outcome = Result<(), Box<dyn Error>>;

/// `(package name, manifest path)` of each workspace member.
type Members = Vec<(String, PathBuf)>;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn metadata(manifest: &Path) -> Result<Value, Box<dyn Error>> {
    let cargo = std::env::var_os("CARGO").ok_or("CARGO is not set")?;
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .arg("--manifest-path")
        .arg(manifest)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// `(package name, manifest path)` of every workspace member named by
/// `workspace_members`, listed or implicit.
fn workspace_members(metadata: &Value) -> Result<Members, Box<dyn Error>> {
    let ids: Vec<&str> = metadata
        .get("workspace_members")
        .and_then(Value::as_array)
        .ok_or("no workspace_members array")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("no packages array")?;
    let mut members = Vec::new();
    for package in packages {
        let field = |name: &str| package.get(name).and_then(Value::as_str);
        if field("id").is_some_and(|id| ids.contains(&id)) {
            let name = field("name").ok_or("member without a name")?;
            let path = field("manifest_path").ok_or("member without a manifest")?;
            members.push((name.to_owned(), PathBuf::from(path)));
        }
    }
    if members.len() != ids.len() {
        return Err(format!("{} members, {} packages found", ids.len(), members.len()).into());
    }
    Ok(members)
}

fn manifest(path: &Path) -> Result<Table, Box<dyn Error>> {
    Ok(fs::read_to_string(path)?.parse::<Table>()?)
}

/// The value at `path` inside `table`, through nested tables.
fn lookup<'table>(table: &'table Table, path: &[&str]) -> Option<&'table toml::Value> {
    let (last, parents) = path.split_last()?;
    let mut current = table;
    for key in parents {
        current = current.get(*key)?.as_table()?;
    }
    current.get(*last)
}

/// What an admitted crate must declare as `[lints]`: the workspace lint
/// tables with `unsafe_code` set to `allow`.
fn admitted_lints(root: &Table) -> Result<toml::Value, Box<dyn Error>> {
    let mut lints = lookup(root, &["workspace", "lints"])
        .ok_or("no [workspace.lints]")?
        .clone();
    let rust = lints
        .get_mut("rust")
        .and_then(toml::Value::as_table_mut)
        .ok_or("no [workspace.lints.rust]")?;
    rust.insert("unsafe_code".to_owned(), toml::Value::from("allow"));
    Ok(lints)
}

/// The violation, if any, of member `name` with manifest `member`.
fn lint_violation(name: &str, member: &Table, admitted: &toml::Value) -> Option<String> {
    let lints = member.get("lints");
    if ADMITTED.contains(&name) {
        return (lints != Some(admitted))
            .then(|| format!("{name} does not copy the workspace lints"));
    }
    let mut inherits = Table::new();
    inherits.insert("workspace".to_owned(), toml::Value::from(true));
    (lints != Some(&toml::Value::Table(inherits)))
        .then(|| format!("{name} does not inherit exactly the workspace lints"))
}

#[test]
fn the_workspace_forbids_unsafe_code() -> Outcome {
    let root = manifest(&repository().join("Cargo.toml"))?;

    let level = lookup(&root, &["workspace", "lints", "rust", "unsafe_code"]);
    assert_eq!(level.and_then(toml::Value::as_str), Some("forbid"));
    Ok(())
}

#[test]
fn only_the_admitted_crates_leave_the_workspace_lints() -> Outcome {
    let root_path = repository().join("Cargo.toml");
    let admitted = admitted_lints(&manifest(&root_path)?)?;
    let members = workspace_members(&metadata(&root_path)?)?;

    let mut violations = Vec::new();
    for (name, path) in &members {
        violations.extend(lint_violation(name, &manifest(path)?, &admitted));
    }
    for name in ADMITTED {
        assert!(
            members.iter().any(|(member, _)| member == name),
            "{name} is not a member"
        );
    }
    assert!(members.len() > ADMITTED.len(), "{} members", members.len());
    assert_eq!(violations, Vec::<String>::new());
    Ok(())
}

#[test]
fn an_implicit_member_with_its_own_lint_table_is_caught() -> Outcome {
    // `implicit` is in `workspace_members` only because a member depends on
    // it by path; no `members` list names it.
    let metadata: Value = serde_json::from_str(
        r#"{"workspace_members": ["path+file:///w/implicit#0.0.0"],
            "packages": [{"id": "path+file:///w/implicit#0.0.0",
                          "name": "implicit",
                          "manifest_path": "/w/implicit/Cargo.toml"}]}"#,
    )?;
    let implicit: Table = "[lints.rust]\nunsafe_code = 'allow'\n".parse()?;
    let admitted: toml::Value = toml::Value::Table("rust = { unsafe_code = 'allow' }".parse()?);

    let members = workspace_members(&metadata)?;
    let violations: Vec<String> = members
        .iter()
        .filter_map(|(name, _)| lint_violation(name, &implicit, &admitted))
        .collect();
    assert_eq!(
        violations,
        ["implicit does not inherit exactly the workspace lints"]
    );
    Ok(())
}

#[test]
fn an_admitted_copy_that_drifts_from_the_workspace_is_caught() -> Outcome {
    let root: Table =
        "[workspace.lints.rust]\nunsafe_code = 'forbid'\nmissing_docs = 'deny'\n".parse()?;
    let drifted: Table = "[lints.rust]\nunsafe_code = 'allow'\nmissing_docs = 'allow'\n".parse()?;

    assert_eq!(
        lint_violation(METER, &drifted, &admitted_lints(&root)?),
        Some(format!("{METER} does not copy the workspace lints"))
    );
    Ok(())
}

#[test]
fn every_fuzz_member_forbids_unsafe_code() -> Outcome {
    let fuzz_path = repository().join("fuzz/Cargo.toml");
    let fuzz_root = manifest(&fuzz_path)?;
    let inherited = lookup(&fuzz_root, &["workspace", "lints", "rust", "unsafe_code"]);
    let members = workspace_members(&metadata(&fuzz_path)?)?;

    let mut violations = Vec::new();
    for (name, path) in &members {
        let member = manifest(path)?;
        let own = lookup(&member, &["lints", "rust", "unsafe_code"]);
        let inherits = lookup(&member, &["lints", "workspace"]) == Some(&toml::Value::from(true));
        let level = if inherits { inherited } else { own };
        if level.and_then(toml::Value::as_str) != Some("forbid") {
            violations.push(format!("{name} does not forbid unsafe_code"));
        }
    }
    assert!(!members.is_empty(), "the fuzz workspace has no members");
    assert_eq!(violations, Vec::<String>::new());
    Ok(())
}

/// Non-dev dependencies on the meter in `cargo metadata` output, as
/// `package -> kind`. Names come from metadata, so renames and manifest
/// spelling cannot hide an edge.
fn non_dev_meter_edges(metadata: &Value) -> Result<Vec<String>, Box<dyn Error>> {
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("no packages array")?;
    let mut edges = Vec::new();
    for package in packages {
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .ok_or("package without a name")?;
        let dependencies = package
            .get("dependencies")
            .and_then(Value::as_array)
            .ok_or("no dependencies")?;
        for dependency in dependencies {
            // A missing or null kind is a normal dependency: fail closed.
            let kind = dependency
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("normal");
            let named = dependency.get("name").and_then(Value::as_str);
            if named == Some(METER) && kind != "dev" {
                edges.push(format!("{name} -> {kind}"));
            }
        }
    }
    Ok(edges)
}

#[test]
fn no_package_depends_on_the_meter_outside_dev_dependencies() -> Outcome {
    let root = repository();
    let workspace = metadata(&root.join("Cargo.toml"))?;
    let fuzz = metadata(&root.join("fuzz/Cargo.toml"))?;

    let workspace_packages = workspace
        .get("packages")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    assert!(
        workspace_packages > ADMITTED.len(),
        "{workspace_packages} packages"
    );
    let mut edges = non_dev_meter_edges(&workspace)?;
    edges.extend(non_dev_meter_edges(&fuzz)?);
    assert_eq!(edges, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_renamed_normal_dependency_on_the_meter_is_caught() -> Outcome {
    let metadata: Value = serde_json::from_str(
        r#"{"packages": [{"name": "third", "dependencies": [
            {"name": "working-memory-meter", "rename": "meter", "kind": null},
            {"name": "working-memory-meter", "kind": "dev"},
            {"name": "working-memory-meter", "kind": "build"}]}]}"#,
    )?;

    assert_eq!(
        non_dev_meter_edges(&metadata)?,
        ["third -> normal", "third -> build"]
    );
    Ok(())
}

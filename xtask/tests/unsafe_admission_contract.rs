//! Structural policy laws for Keep's unsafe admissions.
//!
//! Subject: static/API restriction. `docs/Rust Standards.md` admits exactly
//! two crates that may use `unsafe`: `repository-process-spawn` and the
//! dev-only `working-memory-meter`.
//!
//! The compiler enforces the rest. The workspace lint table sets
//! `unsafe_code = "forbid"`, and a forbidden lint cannot be lowered by any
//! `allow`, `expect` or `cfg_attr` in source, so a member that inherits the
//! workspace lints cannot compile `unsafe` code. These laws check what the
//! compiler cannot: that every member inherits the workspace lints except
//! the two admitted crates, that those two copy every workspace lint except
//! `unsafe_code`, and, from `cargo metadata`, that no package depends on the
//! meter outside a dev-dependency.
//!
//! The lint tables are read by a fail-closed reader: a manifest line that
//! mentions `lints` in any form other than the table headers and keys below
//! is a violation, so an unrecognized spelling refuses instead of passing.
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

const ADMITTED: [&str; 2] = ["repository-process-spawn", "working-memory-meter"];
const METER: &str = "working-memory-meter";

type Outcome = Result<(), Box<dyn Error>>;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// One manifest's lint declarations: the normalized `key=value` lines of
/// each lint table, keyed by header, and every line the reader refused.
#[derive(Debug, Default, PartialEq, Eq)]
struct LintTables {
    tables: Vec<(String, Vec<String>)>,
    refused: Vec<String>,
}

fn normalized(line: &str) -> String {
    line.chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

/// Reads the lint tables of `manifest`, refusing every other mention of
/// `lints`. `prefix` is `""` for member tables and `"workspace."` for the
/// root's workspace tables.
fn lint_tables(manifest: &str, prefix: &str) -> LintTables {
    let headers = |family: &str| -> Vec<String> {
        ["lints", "lints.rust", "lints.clippy", "lints.rustdoc"]
            .iter()
            .map(|table| format!("[{family}{table}]"))
            .collect()
    };
    let accepted = headers(prefix);
    // The root manifest holds both families; the other one is read by the
    // other call, so its headers are neither collected nor refused.
    let other = headers(if prefix.is_empty() { "workspace." } else { "" });
    let mut read = LintTables::default();
    let mut current: Option<usize> = None;
    for raw in manifest.lines() {
        let line = normalized(raw.split('#').next().unwrap_or_default());
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            current = None;
            if accepted.contains(&line) {
                read.tables.push((line, Vec::new()));
                current = Some(read.tables.len().saturating_sub(1));
            } else if line.contains("lints") && !other.contains(&line) {
                read.refused.push(line);
            }
            continue;
        }
        match current.and_then(|index| read.tables.get_mut(index)) {
            Some((_, entries)) => entries.push(line),
            None if line.contains("lints") => read.refused.push(line),
            None => {}
        }
    }
    read
}

/// The workspace members named in the root manifest's one-line list.
fn members(root_manifest: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let line = root_manifest
        .lines()
        .map(normalized)
        .find(|line| line.starts_with("members=["))
        .ok_or("the root manifest has no one-line members list")?;
    let list = line
        .trim_start_matches("members=[")
        .trim_end_matches(']')
        .to_owned();
    Ok(list
        .split(',')
        .map(|member| member.trim_matches('"').to_owned())
        .filter(|member| !member.is_empty())
        .collect())
}

/// Violations of the inheritance rule for a member that is not admitted.
fn inheritance_violations(member: &str, read: &LintTables) -> Vec<String> {
    let inherits = vec![("[lints]".to_owned(), vec!["workspace=true".to_owned()])];
    let mut violations: Vec<String> = read
        .refused
        .iter()
        .map(|line| format!("{member}: unrecognized lint declaration {line}"))
        .collect();
    if read.tables != inherits {
        violations.push(format!(
            "{member} does not inherit exactly the workspace lints"
        ));
    }
    violations
}

/// The workspace tables with `workspace.` dropped from their headers and
/// `unsafe_code` set to `allow`: what an admitted crate must declare.
fn admitted_tables(workspace: &LintTables) -> Vec<(String, Vec<String>)> {
    workspace
        .tables
        .iter()
        .map(|(header, entries)| {
            let entries = entries
                .iter()
                .map(|entry| {
                    if entry.starts_with("unsafe_code=") {
                        "unsafe_code=\"allow\"".to_owned()
                    } else {
                        entry.clone()
                    }
                })
                .collect();
            (header.replacen("[workspace.", "[", 1), entries)
        })
        .collect()
}

#[test]
fn the_workspace_forbids_unsafe_code() -> Outcome {
    let manifest = fs::read_to_string(repository().join("Cargo.toml"))?;
    let workspace = lint_tables(&manifest, "workspace.");

    let rust = workspace
        .tables
        .iter()
        .find(|(header, _)| header == "[workspace.lints.rust]")
        .ok_or("no [workspace.lints.rust] table")?;
    assert!(
        rust.1.contains(&"unsafe_code=\"forbid\"".to_owned()),
        "{:?}",
        rust.1
    );
    assert_eq!(workspace.refused, Vec::<String>::new());
    Ok(())
}

#[test]
fn only_the_admitted_crates_leave_the_workspace_lints() -> Outcome {
    let root = repository();
    let root_manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let required = admitted_tables(&lint_tables(&root_manifest, "workspace."));
    let mut violations = Vec::new();
    let mut checked = 0_usize;
    for member in members(&root_manifest)? {
        let manifest = fs::read_to_string(root.join(&member).join("Cargo.toml"))?;
        let read = lint_tables(&manifest, "");
        checked = checked.saturating_add(1);
        if ADMITTED.contains(&member.as_str()) {
            if read.tables != required || !read.refused.is_empty() {
                violations.push(format!("{member} does not copy the workspace lints"));
            }
        } else {
            violations.extend(inheritance_violations(&member, &read));
        }
    }
    assert!(checked > ADMITTED.len(), "checked {checked} members");
    assert_eq!(violations, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_third_crate_with_its_own_lint_table_is_caught() {
    let manifest = "[package]\nname = \"third\"\n\n[lints.rust]\nunsafe_code = \"allow\"\n";

    assert_eq!(
        inheritance_violations("third", &lint_tables(manifest, "")),
        ["third does not inherit exactly the workspace lints"]
    );
}

#[test]
fn an_unrecognized_lint_spelling_is_refused() {
    let manifest = "[lints]\nworkspace = true\n[package]\nlints.rust.unsafe_code = \"allow\"\n";

    assert_eq!(
        inheritance_violations("third", &lint_tables(manifest, "")),
        ["third: unrecognized lint declaration lints.rust.unsafe_code=\"allow\""]
    );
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

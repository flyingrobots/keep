//! Static policy laws for Keep's unsafe admissions.
//!
//! Subject: static/API restriction. `docs/Rust Standards.md` admits exactly
//! two crates that may permit `unsafe_code`: `repository-process-spawn` and
//! the dev-only `working-memory-meter`. These laws read the committed
//! workspace manifests and Rust sources and refuse a third admission, a
//! member that opts out of the workspace lints, and any dependency on the
//! meter outside a dev-dependency table.
//!
//! Oracle: the written admission list (class 1). The source scan reads
//! attributes, not compiler output: a permission produced by a macro or
//! an `include!` is not seen, which is a review obligation.
//!
//! Size class: medium (reads the checkout).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const ADMITTED: [&str; 2] = [
    "repository-process-spawn/src/lib.rs",
    "working-memory-meter/src/lib.rs",
];
const METER: &str = "working-memory-meter";
const PERMITTING: [&str; 3] = ["allow", "expect", "warn"];

type Outcome = Result<(), Box<dyn Error>>;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The workspace members named in the root manifest's one-line list.
fn members(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let line = manifest
        .lines()
        .find(|line| line.trim_start().starts_with("members = ["))
        .ok_or("the root manifest has no one-line members list")?;
    let list = line
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .ok_or("the members list is not bracketed")?
        .0;
    Ok(list
        .split(',')
        .map(|member| member.trim().trim_matches('"').to_owned())
        .filter(|member| !member.is_empty())
        .collect())
}

/// Directories of Rust source owned by `member`. The root package's
/// directory also holds every other member, so only its own trees count.
fn source_roots(root: &Path, member: &str) -> Vec<PathBuf> {
    if member == "." {
        return ["src", "tests", "benches", "examples"]
            .iter()
            .map(|tree| root.join(tree))
            .collect();
    }
    vec![root.join(member)]
}

fn rust_files(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    if !directory.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.file_name().is_some_and(|name| name == "target") {
            continue;
        }
        if path.is_dir() {
            rust_files(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

/// Whether some attribute in `source` names `unsafe_code` inside an
/// `allow`, `expect` or `warn` list. The attribute is the nearest `#[` or
/// `#![` before each occurrence.
fn permits_unsafe(source: &str) -> bool {
    source.match_indices("unsafe_code").any(|(offset, _)| {
        let before = source.get(..offset).unwrap_or_default();
        let Some(start) = before.rfind("#[").max(before.rfind("#![")) else {
            return false;
        };
        let attribute = before
            .get(start..)
            .unwrap_or_default()
            .trim_start_matches("#!")
            .trim_start_matches('#')
            .trim_start_matches('[');
        PERMITTING
            .iter()
            .any(|level| attribute.trim_start().starts_with(&format!("{level}(")))
    })
}

#[test]
fn only_the_admitted_crates_permit_unsafe_code() -> Outcome {
    let root = repository();
    let mut files = Vec::new();
    for member in members(&root)? {
        for tree in source_roots(&root, &member) {
            rust_files(&tree, &mut files)?;
        }
    }
    let mut permitting = Vec::new();
    for file in &files {
        if permits_unsafe(&fs::read_to_string(file)?) {
            let relative = file.strip_prefix(&root)?.to_string_lossy().into_owned();
            permitting.push(relative.replace('\\', "/"));
        }
    }
    assert!(
        files.len() > ADMITTED.len(),
        "the scan read {} files",
        files.len()
    );
    assert_eq!(permitting, ADMITTED);
    Ok(())
}

#[test]
fn the_workspace_denies_unsafe_code_and_every_member_inherits_it() -> Outcome {
    let root = repository();
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    assert!(manifest.contains("[workspace.lints.rust]\nunsafe_code = \"deny\""));
    for member in members(&root)? {
        let manifest = fs::read_to_string(root.join(&member).join("Cargo.toml"))?;
        assert!(
            manifest.contains("[lints]\nworkspace = true"),
            "{member} does not inherit the workspace lints"
        );
    }
    Ok(())
}

/// Lines of `manifest` that depend on the meter outside a dev-dependency
/// table, as `section: line`.
fn non_dev_meter_dependencies(manifest: &str) -> Vec<String> {
    let mut section = "";
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        }
        let names_meter = line.starts_with(METER)
            || line.contains(&format!("package = \"{METER}\""))
            || (line.starts_with('[') && line.contains(&format!(".{METER}]")));
        let dev = section.contains("dev-dependencies");
        if names_meter && !dev && section.contains("dependencies") {
            found.push(format!("{section}: {line}"));
        }
    }
    found
}

#[test]
fn no_crate_depends_on_the_meter_outside_dev_dependencies() -> Outcome {
    let root = repository();
    let mut manifests = vec![root.join("fuzz/Cargo.toml")];
    for member in members(&root)? {
        manifests.push(root.join(&member).join("Cargo.toml"));
    }
    let mut violations = Vec::new();
    for manifest in &manifests {
        for line in non_dev_meter_dependencies(&fs::read_to_string(manifest)?) {
            violations.push(format!("{}: {line}", manifest.display()));
        }
    }
    assert_eq!(violations, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_normal_dependency_on_the_meter_is_detected() {
    let manifest = "[dependencies]\nworking-memory-meter = { path = \"../m\" }\n\
                    [dev-dependencies]\nworking-memory-meter = { path = \"../m\" }\n";

    assert_eq!(
        non_dev_meter_dependencies(manifest),
        ["[dependencies]: working-memory-meter = { path = \"../m\" }"]
    );
}

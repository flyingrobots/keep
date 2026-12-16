//! This module owns the proof that a law file is a module of its test crate.
//!
//! A `#[test]` function only runs when its file is compiled, and a file under
//! `tests/<crate>/` is compiled only when a `mod` declaration reachable from
//! the crate root `tests/<crate>.rs` names it. Removing that `mod` line leaves
//! the function text in place but the law silently stops running, so the
//! evidence check walks the declarations from the root.
//!
//! The walk reads declarations as text. It follows `#[path = "..."]` and plain
//! `mod name;` declarations with Rust's file-resolution rules, ignores inline
//! `mod name { ... }` blocks, `//` commented-out lines and text inside block
//! comments, and does not evaluate
//! `#[cfg(...)]`: a module gated off on every platform still counts as
//! registered. It reads at most [`MAX_VISITED_FILES`] files of at most
//! [`MAX_SOURCE_BYTES`] each, through the corpus's no-follow opens.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use super::super::corpus_protocol::MAX_SOURCE_BYTES;
use super::super::{Corpus, GoldenError};
use super::block_comments::without_block_comments;

const MAX_VISITED_FILES: usize = 1024;

/// How a module file resolves a plain `mod name;` declaration.
#[derive(Clone, Copy)]
enum Ownership {
    /// A crate root, `mod.rs`, or a `#[path]`-loaded file: `name` is a sibling.
    Directory,
    /// Any other file `stem.rs`: `name` lives under `stem/`.
    Stem,
}

/// The test crate root that must register `law_file`: `tests/<first>.rs`.
pub(super) fn crate_root(law_file: &str) -> Option<String> {
    let rest = law_file.strip_prefix("tests/")?;
    match rest.split_once('/') {
        None => Some(law_file.to_owned()),
        Some((first, _)) => Some(format!("tests/{first}.rs")),
    }
}

/// True when `law_file` is the root or a module reachable from it.
///
/// # Errors
///
/// Returns [`GoldenError`] when a reachable file cannot be read as UTF-8 within
/// bounds, or when the walk exceeds [`MAX_VISITED_FILES`].
pub(super) fn is_registered(
    repository: &Corpus,
    root: &str,
    law_file: &str,
) -> Result<bool, GoldenError> {
    let target = PathBuf::from(law_file);
    let mut pending = vec![(PathBuf::from(root), Ownership::Directory)];
    let mut visited = BTreeSet::new();
    while let Some((file, ownership)) = pending.pop() {
        if file == target {
            return Ok(true);
        }
        if !visited.insert(file.clone()) {
            continue;
        }
        if visited.len() > MAX_VISITED_FILES {
            return Err(GoldenError::violation(format!(
                "{root}: module walk exceeds {MAX_VISITED_FILES} files"
            )));
        }
        let Some(text) = read_module(repository, &file)? else {
            continue;
        };
        let code = without_block_comments(&text);
        pending.extend(children(&file, ownership, &code));
    }
    Ok(false)
}

/// Reads a module file; `None` when it is absent or not a regular file, since
/// a declaration naming no file would not compile and registers nothing.
fn read_module(repository: &Corpus, file: &Path) -> Result<Option<String>, GoldenError> {
    let label = file.to_string_lossy();
    let Ok(source) = repository.source_file(&label) else {
        return Ok(None);
    };
    let bytes = source.bounded_bytes(MAX_SOURCE_BYTES, &label)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|source| GoldenError::Utf8 {
            path: file.to_path_buf(),
            source,
        })
}

fn children(file: &Path, ownership: Ownership, text: &str) -> Vec<(PathBuf, Ownership)> {
    let directory = file.parent().unwrap_or_else(|| Path::new(""));
    let mut found = Vec::new();
    let mut path_attribute: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if let Some(value) = path_value(line) {
            path_attribute = Some(value);
        } else if let Some(name) = declared_module(line) {
            match path_attribute.take() {
                Some(value) => found.extend(
                    normalize(&directory.join(value)).map(|path| (path, Ownership::Directory)),
                ),
                None => found.extend(plain_candidates(file, directory, ownership, name)),
            }
        } else if !line.starts_with("#[") && !line.is_empty() {
            path_attribute = None;
        }
    }
    found
}

fn plain_candidates(
    file: &Path,
    directory: &Path,
    ownership: Ownership,
    name: &str,
) -> Vec<(PathBuf, Ownership)> {
    let base = match ownership {
        Ownership::Directory => directory.to_path_buf(),
        Ownership::Stem => file.with_extension(""),
    };
    vec![
        (base.join(format!("{name}.rs")), Ownership::Stem),
        (base.join(name).join("mod.rs"), Ownership::Directory),
    ]
}

/// The value of a `#[path = "..."]` attribute line.
fn path_value(line: &str) -> Option<&str> {
    let inner = line.strip_prefix("#[path")?.trim_start();
    let quoted = inner.strip_prefix('=')?.trim().strip_suffix(']')?.trim();
    quoted.strip_prefix('"')?.strip_suffix('"')
}

/// The module name of an out-of-line `mod name;` declaration, any visibility.
fn declared_module(line: &str) -> Option<&str> {
    let after_visibility = match line.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(')')?.1.trim_start(),
        Some(rest) => rest.trim_start(),
        None => line,
    };
    let name = after_visibility
        .strip_prefix("mod ")?
        .trim()
        .strip_suffix(';')?;
    let identifier = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    identifier.then_some(name)
}

/// Resolves `.` and `..` lexically; `None` when the path leaves the repository.
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.iter().collect())
}

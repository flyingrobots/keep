//! This module owns a necessary condition for a fixture file to be part of
//! its tree: a file already named from the crate root names it.
//!
//! A file is named by text that holds `mod <its module>;` or its own file
//! name, as a `#[path]` value or an `include!` argument does, after `\x` and
//! `\u{..}` escapes are decoded. The check reads no syntax, so it can accept
//! a file the compiler never loads. It exists to refuse the opposite: a
//! misnamed or orphaned file that no mechanism could have read, whose row
//! would otherwise record a violation that is not in the tree.
//!
//! A compile of each tree would be exact but is not used: a test process has
//! no pinned `rustc`, several fixtures load a file only under `cfg(test)` or
//! on Unix, and ninety process launches are not a small test.

use std::collections::{BTreeMap, BTreeSet};

/// The crate root every fixture tree starts from.
const CRATE_ROOT: &str = "src/lib.rs";

/// The files of `sources` that the crate root names, directly or through
/// files it names.
pub(crate) fn named_from_root(sources: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut named = BTreeSet::from([CRATE_ROOT.to_owned()]);
    loop {
        let namers: Vec<String> = named
            .iter()
            .filter_map(|file| sources.get(file))
            .map(|text| unescaped(text))
            .collect();
        let found: Vec<String> = sources
            .keys()
            .filter(|file| !named.contains(*file))
            .filter(|file| namers.iter().any(|text| names(text, file)))
            .cloned()
            .collect();
        if found.is_empty() {
            return named;
        }
        named.extend(found);
    }
}

/// Whether decoded source `text` names `file` as a module or by file name.
fn names(text: &str, file: &str) -> bool {
    let file_name = file.rsplit('/').next().unwrap_or(file);
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let module = stem
        .strip_suffix("/mod")
        .unwrap_or(stem)
        .rsplit('/')
        .next()
        .unwrap_or(stem);
    text.contains(file_name) || text.contains(&format!("mod {module};"))
}

/// `text` with each `\xNN` and `\u{N}` escape replaced by its character.
pub(crate) fn unescaped(text: &str) -> String {
    let mut pieces = text.split('\\');
    let mut plain = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        if let Some((character, rest)) = escape(piece) {
            plain.push(character);
            plain.push_str(rest);
        } else {
            plain.push('\\');
            plain.push_str(piece);
        }
    }
    plain
}

/// The character an escape body opens with, and the text after it.
fn escape(piece: &str) -> Option<(char, &str)> {
    let (digits, rest) = match piece.strip_prefix('x') {
        Some(hexadecimal) => hexadecimal.split_at_checked(2)?,
        None => piece.strip_prefix("u{")?.split_once('}')?,
    };
    let scalar = u32::from_str_radix(digits, 16).ok()?;
    Some((char::from_u32(scalar)?, rest))
}

//! This module owns the byte-identity witness of a whole store directory.
//!
//! Entries are keyed by relative path in a sorted map, so the comparison does
//! not depend on the order in which the filesystem lists a directory.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult<T> = Result<T, Box<dyn Error>>;

/// Every entry under a store root with the BLAKE3 digest of each file's bytes.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct StoreBytes(BTreeMap<PathBuf, EntryWitness>);

#[derive(Debug, Eq, PartialEq)]
enum EntryWitness {
    Directory,
    File([u8; 32]),
    Link(PathBuf),
}

impl StoreBytes {
    /// Number of regular files witnessed; zero means the witness saw no store.
    pub(super) fn file_count(&self) -> usize {
        self.0
            .values()
            .filter(|entry| matches!(entry, EntryWitness::File(_)))
            .count()
    }
}

/// Walks `root` without following links and digests every regular file.
///
/// Any entry that is not a directory, regular file or symbolic link fails,
/// so an unrecognised kind cannot pass as unchanged.
pub(super) fn observe(root: &Path) -> TestResult<StoreBytes> {
    let mut entries = BTreeMap::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(root.join(&relative))? {
            let name = relative.join(entry?.file_name());
            let witness = witness(root, &name, &mut pending)?;
            entries.insert(name, witness);
        }
    }
    let observed = StoreBytes(entries);
    if observed.file_count() == 0 {
        return Err("store witness found no regular file".into());
    }
    Ok(observed)
}

fn witness(root: &Path, name: &Path, pending: &mut Vec<PathBuf>) -> TestResult<EntryWitness> {
    let path = root.join(name);
    let kind = fs::symlink_metadata(&path)?.file_type();
    if kind.is_dir() {
        pending.push(name.to_owned());
        Ok(EntryWitness::Directory)
    } else if kind.is_symlink() {
        Ok(EntryWitness::Link(fs::read_link(&path)?))
    } else if kind.is_file() {
        Ok(EntryWitness::File(
            *blake3::hash(&fs::read(&path)?).as_bytes(),
        ))
    } else {
        Err(format!("unrecognised store entry kind at {}", name.display()).into())
    }
}

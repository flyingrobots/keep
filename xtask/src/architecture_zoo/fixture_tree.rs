//! This module owns assembling a zoo fixture into the source tree it stands
//! for: the corpus base tree with the fixture's own files laid over it.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::manifest::{ZooRow, parse};

/// The committed corpus, relative to the repository root.
const CORPUS: &str = "conformance/architecture-zoo/v1";

/// A corpus file or directory that could not be read.
#[derive(Debug)]
pub(crate) struct CorpusReadError {
    path: PathBuf,
    source: io::Error,
}

impl fmt::Display for CorpusReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "cannot read zoo path {}", self.path.display())
    }
}

impl Error for CorpusReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// The corpus directory. Reading it trusts the checkout: it follows what
/// the directory holds and is not an admission boundary.
pub(crate) struct Zoo {
    root: PathBuf,
}

impl Zoo {
    /// The corpus committed beside this crate.
    pub(crate) fn committed() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(CORPUS);
        Self { root }
    }

    /// The admitted manifest rows, in file order.
    pub(crate) fn manifest(&self) -> Result<Vec<ZooRow>, Box<dyn Error>> {
        Ok(parse(&self.text("manifest.tsv")?)?)
    }

    /// One corpus file as text.
    pub(crate) fn text(&self, relative: &str) -> Result<String, CorpusReadError> {
        read(&self.root.join(relative), |path| fs::read_to_string(path))
    }

    /// The fixture directories the corpus holds.
    pub(crate) fn fixtures(&self) -> Result<BTreeSet<String>, CorpusReadError> {
        entries(&self.root.join("fixtures")).map(|found| found.into_keys().collect())
    }

    /// The files a fixture lays over the base tree, by tree-relative path.
    pub(crate) fn overlay(
        &self,
        fixture: &str,
    ) -> Result<BTreeMap<String, String>, CorpusReadError> {
        tree(&self.root.join("fixtures").join(fixture))
    }

    /// The whole tree a fixture stands for.
    pub(crate) fn sources(
        &self,
        fixture: &str,
    ) -> Result<BTreeMap<String, String>, CorpusReadError> {
        let mut sources = tree(&self.root.join("base"))?;
        sources.extend(self.overlay(fixture)?);
        Ok(sources)
    }
}

fn read<T>(path: &Path, reader: impl Fn(&Path) -> io::Result<T>) -> Result<T, CorpusReadError> {
    reader(path).map_err(|source| CorpusReadError {
        path: path.to_owned(),
        source,
    })
}

/// The entries of one directory by name.
fn entries(directory: &Path) -> Result<BTreeMap<String, PathBuf>, CorpusReadError> {
    let listing = read(directory, |path| fs::read_dir(path))?;
    let mut found = BTreeMap::new();
    for entry in listing {
        let entry = entry.map_err(|source| CorpusReadError {
            path: directory.to_owned(),
            source,
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        found.insert(name, entry.path());
    }
    Ok(found)
}

/// Every file below `directory`, keyed by its `/`-separated relative path.
fn tree(directory: &Path) -> Result<BTreeMap<String, String>, CorpusReadError> {
    let mut files = BTreeMap::new();
    let mut pending = vec![(String::new(), directory.to_owned())];
    while let Some((prefix, path)) = pending.pop() {
        for (name, entry) in entries(&path)? {
            let relative = format!("{prefix}{name}");
            if entry.is_dir() {
                pending.push((format!("{relative}/"), entry));
            } else {
                files.insert(relative, read(&entry, |file| fs::read_to_string(file))?);
            }
        }
    }
    Ok(files)
}

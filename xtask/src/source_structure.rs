//! This module owns source inventory orchestration and the 500-line law.

mod architectural_exception;
mod decision_record;
mod exception_ratchet;
mod exception_record_error;
mod exception_register;
mod forbidden_filename;
mod import_direction;
mod python_source;
mod repository_path;
mod source_error;
mod source_file;
mod source_inventory;
mod source_kind;

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use crate::repository_file::RepositoryRoot;
use decision_record::DecisionRecords;
use exception_ratchet::EXCEPTION_CEILING;
use exception_register::ARCHITECTURAL_EXCEPTIONS;
use repository_path::RepositoryPath;
pub(super) use source_error::SourceStructureError;
use source_file::{AdmittedSource, FileExecution, SourceFileAdmission, TrackedFileMode};
#[cfg(test)]
use source_inventory::{
    PRESENT_PATH_ARGUMENTS, select as select_source_inventory, select_source_paths,
};
use source_inventory::{SourceInventory, collect as source_paths};
use source_kind::is_extensionless_file;

const SOURCE_MODULE_HARD_LIMIT_LINES: u64 = 500;

pub(super) fn check(repository_root: &Path) -> Result<(), SourceStructureError> {
    let source_root =
        RepositoryRoot::open(repository_root).map_err(|source| SourceStructureError::Inspect {
            path: repository_root.to_owned(),
            source,
        })?;
    verify_source_root(&source_root, repository_root)?;
    let process_directory =
        source_root
            .process_directory()
            .map_err(|source| SourceStructureError::Inspect {
                path: repository_root.to_owned(),
                source,
            })?;
    let paths = source_paths(&process_directory)?;
    verify_source_root(&source_root, repository_root)?;
    let crate_sources = import_direction::crate_sources(&paths.modules);
    let decision_records = DecisionRecords::read(&source_root, &paths.executable_candidates)?;
    let violations = inventory_violations(&source_root, paths)?;
    let import_direction = exception_ratchet::hold(
        ARCHITECTURAL_EXCEPTIONS,
        EXCEPTION_CEILING,
        &decision_records,
    )
    .map_err(SourceStructureError::from)
    .and_then(|register| import_direction::check(&source_root, &crate_sources, register));
    verify_source_root(&source_root, repository_root)?;
    if violations.is_empty() {
        import_direction
    } else {
        Err(SourceStructureError::Violations {
            maximum: SOURCE_MODULE_HARD_LIMIT_LINES,
            paths: violations,
        })
    }
}

fn verify_source_root(
    source_root: &RepositoryRoot,
    repository_root: &Path,
) -> Result<(), SourceStructureError> {
    match source_root.is_current_path() {
        Ok(true) => Ok(()),
        Ok(false) => Err(SourceStructureError::RepositoryRootChanged(
            repository_root.to_owned(),
        )),
        Err(source) => Err(SourceStructureError::Inspect {
            path: repository_root.to_owned(),
            source,
        }),
    }
}

fn inventory_violations(
    source_root: &RepositoryRoot,
    inventory: SourceInventory,
) -> Result<Vec<std::path::PathBuf>, SourceStructureError> {
    let SourceInventory {
        modules,
        executable_candidates,
        tracked_modes,
    } = inventory;
    let mut violations = Vec::new();
    for relative in executable_candidates {
        let tracked_mode = tracked_modes.get(relative.as_path()).copied();
        let source = admit_regular(source_root, relative.as_path(), tracked_mode)?;
        if source.execution() == FileExecution::Executable
            && source_line_count(source_root, &source)? == SourceLineCount::Exceeded
        {
            violations.push(relative.as_path().to_owned());
        }
    }
    violations.extend(source_violations_with_modes(
        source_root,
        modules,
        &tracked_modes,
    )?);
    violations.sort();
    Ok(violations)
}

#[cfg(test)]
fn source_violations(
    source_root: &RepositoryRoot,
    paths: Vec<RepositoryPath>,
) -> Result<Vec<std::path::PathBuf>, SourceStructureError> {
    source_violations_with_modes(source_root, paths, &BTreeMap::new())
}

fn source_violations_with_modes(
    source_root: &RepositoryRoot,
    paths: Vec<RepositoryPath>,
    tracked_modes: &BTreeMap<std::path::PathBuf, TrackedFileMode>,
) -> Result<Vec<std::path::PathBuf>, SourceStructureError> {
    let mut violations = Vec::new();
    for relative in paths {
        let tracked_mode = tracked_modes.get(relative.as_path()).copied();
        let source = admit_regular(source_root, relative.as_path(), tracked_mode)?;
        forbidden_filename::admit(relative.as_path())?;
        if is_extensionless_file(relative.as_str().as_bytes())
            && source.execution() == FileExecution::NonExecutable
        {
            continue;
        }
        let lines = source_line_count(source_root, &source)?;
        if lines == SourceLineCount::Exceeded {
            violations.push(relative.as_path().to_owned());
        }
    }
    Ok(violations)
}

fn admit_regular(
    source_root: &RepositoryRoot,
    relative: &Path,
    tracked_mode: Option<TrackedFileMode>,
) -> Result<AdmittedSource, SourceStructureError> {
    match AdmittedSource::admit(source_root, relative, tracked_mode)? {
        SourceFileAdmission::Regular(source) => Ok(source),
        SourceFileAdmission::NonRegular => Err(SourceStructureError::NonRegular(
            source_root.display_path(relative),
        )),
    }
}

fn source_line_count(
    source_root: &RepositoryRoot,
    source: &AdmittedSource,
) -> Result<SourceLineCount, SourceStructureError> {
    let lines = line_count(BufReader::new(source.file())).map_err(|error| {
        SourceStructureError::Inspect {
            path: source.path().to_owned(),
            source: error,
        }
    })?;
    source.verify_current(source_root)?;
    Ok(lines)
}

const fn exceeds_hard_limit(lines: u64) -> bool {
    lines > SOURCE_MODULE_HARD_LIMIT_LINES
}

fn line_count(mut reader: impl BufRead) -> Result<SourceLineCount, io::Error> {
    let mut counter = LineCounter::default();
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            break;
        }
        for byte in buffer {
            if let Some(lines) = counter.observe(*byte)? {
                return Ok(lines);
            }
        }
        let consumed = buffer.len();
        reader.consume(consumed);
    }
    counter.finish()
}

#[derive(Default)]
struct LineCounter {
    completed: u64,
    in_line: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SourceLineCount {
    Exceeded,
    Within(u64),
}

impl LineCounter {
    fn observe(&mut self, byte: u8) -> Result<Option<SourceLineCount>, io::Error> {
        if !self.in_line {
            let current = self.next_line()?;
            if exceeds_hard_limit(current) {
                return Ok(Some(SourceLineCount::Exceeded));
            }
            self.in_line = true;
        }
        if byte == b'\n' {
            self.completed = self.next_line()?;
            self.in_line = false;
        }
        Ok(None)
    }

    fn finish(&self) -> Result<SourceLineCount, io::Error> {
        if self.in_line {
            self.next_line().map(SourceLineCount::Within)
        } else {
            Ok(SourceLineCount::Within(self.completed))
        }
    }

    fn next_line(&self) -> Result<u64, io::Error> {
        self.completed
            .checked_add(1)
            .ok_or_else(|| io::Error::other("source line count overflow"))
    }
}

#[cfg(test)]
#[path = "source_structure/architecture_zoo_resolver_tests.rs"]
mod architecture_zoo_resolver_tests;
#[cfg(test)]
#[path = "source_structure/executable_candidate_tests.rs"]
mod executable_candidate_tests;
#[cfg(test)]
#[path = "source_structure/pure_rust_tests.rs"]
mod pure_rust_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "source_structure/filename_policy_tests.rs"]
mod filename_policy_tests;

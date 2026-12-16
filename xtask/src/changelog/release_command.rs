//! This module owns the `release` and `replay` command lines: which
//! arguments they take, and the order in which `release --write` changes the
//! working tree.
//!
//! `release --write` computes everything before writing anything. It then
//! creates the release-inputs record, refusing to replace one, and only after
//! that rewrites `CHANGELOG.md`. Both are working-tree files on a release
//! branch: a run that dies between the two writes leaves an uncommitted record
//! and an unchanged changelog, which `git status` shows and `git restore` or a
//! rerun after deleting the record recovers.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{Read as _, Write};
use std::path::Path;

use super::changelog_error::{ChangelogError, RecordProblem};
use super::release_document::fold;
use super::release_identity::ReleaseVersion;
use super::release_inputs::{ReleaseInputs, ReleaseRange};
use super::release_inputs_record::{self, RECORD_MAXIMUM_BYTES};
use super::release_sources;
use super::utc_instant::ReleaseDate;

const RELEASE_USAGE: &str = "release FROM TO VERSION [--date YYYY-MM-DD] [--write]";
const REPLAY_USAGE: &str = "replay RECORD";
/// Where `release --write` commits each release's inputs.
pub(super) const RECORD_DIRECTORY: &str = "docs/releases";

/// Whether `release` prints the section or writes it into the tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReleaseOutput {
    Print,
    Write,
}

struct ReleaseRequest {
    from: String,
    to: String,
    version: ReleaseVersion,
    date: Option<ReleaseDate>,
    output: ReleaseOutput,
}

/// Runs `release`.
///
/// # Errors
///
/// Returns every argument, source, rendering and file refusal.
pub(super) fn release(
    root: &Path,
    arguments: Vec<String>,
    output: &mut impl Write,
) -> Result<(), ChangelogError> {
    let request = release_request(arguments)?;
    let date = match request.date {
        Some(date) => date,
        None => ReleaseDate::today().ok_or(ChangelogError::Clock)?,
    };
    let range = ReleaseRange {
        from: release_sources::resolve(root, &request.from)?,
        to: release_sources::resolve(root, &request.to)?,
    };
    let changes = release_sources::merges(root, &range)?
        .iter()
        .map(|merge| release_sources::change(root, merge))
        .collect::<Result<Vec<_>, _>>()?;
    let inputs = ReleaseInputs::new(request.version, date, range, changes)?;
    let section = inputs.render()?;
    match request.output {
        ReleaseOutput::Print => output
            .write_all(section.as_bytes())
            .map_err(ChangelogError::Output),
        ReleaseOutput::Write => write_release(root, &inputs, &section),
    }
}

/// Runs `replay`: renders the section a committed record holds.
///
/// # Errors
///
/// Returns file, record and rendering refusals.
pub(super) fn replay(
    root: &Path,
    arguments: Vec<String>,
    output: &mut impl Write,
) -> Result<(), ChangelogError> {
    let [record] =
        <[String; 1]>::try_from(arguments).map_err(|_| ChangelogError::Usage(REPLAY_USAGE))?;
    let path = root.join(record);
    let file = fs::File::open(&path).map_err(|source| file_error(&path, "open", source))?;
    let limit = u64::try_from(RECORD_MAXIMUM_BYTES)
        .ok()
        .and_then(|limit| limit.checked_add(1))
        .ok_or(ChangelogError::Record {
            line: 0,
            problem: RecordProblem::TooLarge,
        })?;
    let mut bytes = Vec::new();
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|source| file_error(&path, "read", source))?;
    let section = release_inputs_record::decode(&bytes)?.render()?;
    output
        .write_all(section.as_bytes())
        .map_err(ChangelogError::Output)
}

fn release_request(arguments: Vec<String>) -> Result<ReleaseRequest, ChangelogError> {
    let usage = || ChangelogError::Usage(RELEASE_USAGE);
    let mut arguments = arguments.into_iter();
    let (Some(from), Some(to), Some(version)) =
        (arguments.next(), arguments.next(), arguments.next())
    else {
        return Err(usage());
    };
    let version = ReleaseVersion::parse(&version).ok_or(ChangelogError::InvalidValue {
        field: "VERSION",
        observed: version,
    })?;
    let mut date = None;
    let mut output = ReleaseOutput::Print;
    while let Some(flag) = arguments.next() {
        match flag.as_str() {
            "--write" if output == ReleaseOutput::Print => output = ReleaseOutput::Write,
            "--date" if date.is_none() => {
                let text = arguments.next().ok_or_else(usage)?;
                date = Some(
                    ReleaseDate::parse(&text).ok_or(ChangelogError::InvalidValue {
                        field: "--date",
                        observed: text,
                    })?,
                );
            }
            _ => return Err(usage()),
        }
    }
    Ok(ReleaseRequest {
        from,
        to,
        version,
        date,
        output,
    })
}

fn write_release(root: &Path, inputs: &ReleaseInputs, section: &str) -> Result<(), ChangelogError> {
    let changelog_path = root.join("CHANGELOG.md");
    let changelog = fs::read_to_string(&changelog_path)
        .map_err(|source| file_error(&changelog_path, "read", source))?;
    let folded = fold(&changelog, inputs.version(), section)?;
    let record = release_inputs_record::encode(inputs)?;
    let directory = root.join(RECORD_DIRECTORY);
    fs::create_dir_all(&directory).map_err(|source| file_error(&directory, "create", source))?;
    let record_path = directory.join(format!("{}.release-inputs", inputs.version()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&record_path)
        .map_err(|source| file_error(&record_path, "create", source))?;
    file.write_all(record.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|source| file_error(&record_path, "write", source))?;
    fs::write(&changelog_path, folded)
        .map_err(|source| file_error(&changelog_path, "write", source))
}

fn file_error(path: &Path, action: &'static str, source: std::io::Error) -> ChangelogError {
    ChangelogError::File {
        path: path.to_owned(),
        action,
        source,
    }
}

/// Converts command-line arguments to Unicode.
///
/// # Errors
///
/// Refuses a non-Unicode argument.
pub(super) fn unicode_arguments(
    arguments: impl Iterator<Item = OsString>,
) -> Result<Vec<String>, ChangelogError> {
    arguments
        .map(|argument| {
            argument
                .into_string()
                .map_err(|argument| ChangelogError::InvalidValue {
                    field: "argument",
                    observed: argument.to_string_lossy().into_owned(),
                })
        })
        .collect()
}

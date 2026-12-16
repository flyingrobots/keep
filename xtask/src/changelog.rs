//! This module owns the pull request changelog contract of
//! flyingrobots/keep#383: contributors describe a change in their pull
//! request's `## Changelog` section, the `PR Changelog` check refuses an edit
//! to `CHANGELOG.md`, and only the release command writes `CHANGELOG.md`.
//!
//! Changelog text comes only from what contributors wrote in their sections.
//! Nothing here generates, rewrites or summarizes an entry: the release copies
//! each section as written and adds only the `(#N)` reference.
//!
//! ```text
//! cargo xtask changelog check
//! cargo xtask changelog release FROM TO VERSION [--date YYYY-MM-DD] [--write]
//! cargo xtask changelog replay RECORD
//! ```

#[allow(
    clippy::redundant_pub_crate,
    reason = "the task-error boundary aggregates these refusals"
)]
mod changelog_error;
mod changelog_error_display;
mod edit_check;
mod entry_render;
mod first_parent;
mod gh_pull_request;
mod markdown_line;
mod release_command;
mod release_document;
#[cfg(test)]
mod release_fixture;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the typed refusals name these identifiers at the task-error boundary"
)]
mod release_identity;
mod release_inputs;
mod release_inputs_record;
mod release_sources;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the typed refusals name the section problem at the task-error boundary"
)]
mod section;
mod section_digest;
mod utc_instant;

use std::env;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

pub(crate) use changelog_error::ChangelogError;
use edit_check::{ChangelogEdit, CheckReport};
use section::SectionKind;

const USAGE: &str = "<check|release|replay>";

/// Runs one changelog command.
///
/// # Errors
///
/// Returns the command's typed refusal.
pub(crate) fn run(
    root: &Path,
    mut arguments: impl Iterator<Item = OsString>,
    output: &mut impl Write,
) -> Result<(), ChangelogError> {
    let command = arguments.next().ok_or(ChangelogError::Usage(USAGE))?;
    let arguments = release_command::unicode_arguments(arguments)?;
    match command.to_str() {
        Some("check") if arguments.is_empty() => {
            let facts = edit_check::facts_from(env::var_os)?;
            let report = edit_check::check(&facts)?;
            output
                .write_all(report_text(report).as_bytes())
                .map_err(ChangelogError::Output)
        }
        Some("check") => Err(ChangelogError::Usage("check")),
        Some("release") => release_command::release(root, arguments, output),
        Some("replay") => release_command::replay(root, arguments, output),
        _ => Err(ChangelogError::Usage(USAGE)),
    }
}

/// Describes an accepted pull request. An unreadable section is reported as a
/// GitHub Actions warning annotation, because a release will refuse it.
fn report_text(report: CheckReport) -> String {
    let section = match report.section {
        SectionKind::Missing => String::from("no `## Changelog` section; no entry"),
        SectionKind::Empty => String::from("an empty `## Changelog` section; no entry"),
        SectionKind::NoEntry => String::from("a `none:` section; no entry"),
        SectionKind::Entry => String::from("a changelog entry"),
        SectionKind::Malformed(reason) => format!(
            "an unreadable `## Changelog` section\n\
             ::warning title=PR Changelog::the `## Changelog` section has {reason}; \
             a release will refuse it until the description is fixed"
        ),
    };
    let changelog = match report.changelog {
        ChangelogEdit::Untouched => "CHANGELOG.md is untouched",
        ChangelogEdit::ExemptReleaseBranch => "CHANGELOG.md edit allowed on a release branch",
        ChangelogEdit::ExemptCreatedBeforeCutoff => {
            "CHANGELOG.md edit allowed: the pull request predates the transition cutoff"
        }
    };
    format!("PR Changelog: {section}\nPR Changelog: {changelog}\n")
}

//! Repository-owned verification and maintenance commands.

#![deny(warnings)]
#![forbid(unsafe_code)]

#[cfg(test)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the corpus reader is shared by the tests of each mechanism"
)]
mod architecture_zoo;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command dispatcher owns this private repository task"
)]
mod benchmark_baseline;
#[allow(
    clippy::redundant_pub_crate,
    reason = "bounded process execution is shared by sibling repository tasks"
)]
mod bounded_process;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod changelog;
mod diagnostic;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod documentation_integrity;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod durability_crash_matrix;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the external digest witness is shared by sibling repository tasks"
)]
mod external_digest;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod filesystem_campaign;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod fuzz_campaign;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the parent command dispatcher is the only consumer"
)]
mod fuzz_seed_corpus;
#[allow(
    clippy::redundant_pub_crate,
    reason = "bounded Git inventory is shared by sibling repository tasks"
)]
mod git_inventory;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the parent command dispatcher is the only consumer"
)]
mod golden_file_worldline;
#[allow(
    clippy::redundant_pub_crate,
    reason = "bounded process output is shared by sibling adapters"
)]
mod process_output;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the command and task-error boundaries are sibling consumers"
)]
mod protocol_conformance;
#[allow(
    clippy::redundant_pub_crate,
    reason = "repository file admission is shared by sibling repository tasks"
)]
mod repository_file;
#[cfg(test)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "repository fixture execution is shared by sibling test modules"
)]
mod repository_fixture;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the parent command dispatcher is the only consumer"
)]
mod resource_profile;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the parent command dispatcher is the only consumer"
)]
mod source_structure;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the parent command dispatcher is the only consumer"
)]
mod task_error;
#[allow(
    clippy::redundant_pub_crate,
    reason = "scoped evidence directories are shared by verification and test modules"
)]
mod test_directory;

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::Path;

use task_error::TaskError;

fn main() -> Result<(), TaskError> {
    run(env::args_os().skip(1))
}

fn run(mut arguments: impl Iterator<Item = OsString>) -> Result<(), TaskError> {
    let command = arguments
        .next()
        .ok_or(TaskError::Usage)?
        .into_string()
        .map_err(|_| TaskError::InvalidCommandEncoding)?;
    let repository_root = repository_root()?;
    if command == "fuzz" {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        fuzz_campaign::run(repository_root, arguments, &mut output)?;
        return Ok(());
    }
    if command == "changelog" {
        let stdout = io::stdout();
        changelog::run(repository_root, arguments, &mut stdout.lock())?;
        return Ok(());
    }
    if command == "filesystem-campaign" {
        let stdout = io::stdout();
        filesystem_campaign::run(arguments, &mut stdout.lock())?;
        return Ok(());
    }
    if command == "durability-crash-matrix" {
        durability_crash_matrix::run(repository_root, arguments)?;
        return Ok(());
    }
    if command == "__durability-crash-child" {
        durability_crash_matrix::run_child(arguments)?;
        return Ok(());
    }
    if command == resource_profile::LAUNCH_COMMAND {
        resource_profile::run_launch(arguments)?;
        return Ok(());
    }
    if command == resource_profile::STAGE_COMMAND {
        resource_profile::run_stage(arguments)?;
        return Ok(());
    }
    refuse_extra(&mut arguments)?;
    match command.as_str() {
        "benchmark-baseline" => {
            benchmark_baseline::run(repository_root)?;
        }
        "cdc-profile-conformance-check" => {
            protocol_conformance::check_cdc_profile(repository_root)?;
        }
        "chunk-id-conformance-check" => {
            protocol_conformance::check_chunk_identity(repository_root)?;
        }
        "conformance-check" => {
            protocol_conformance::check(repository_root)?;
        }
        "documentation-integrity-check" => {
            documentation_integrity::check(repository_root)?;
        }
        "documentation-policy-profile" => {
            let stdout = io::stdout();
            resource_profile::run_documentation_policy(repository_root, &mut stdout.lock())?;
        }
        "documentation-refusal-check" => {
            documentation_integrity::check_refusals()?;
        }
        "prepare-fuzz-corpus" => {
            fuzz_seed_corpus::prepare(repository_root)?;
        }
        "golden-file-worldline-check" => {
            golden_file_worldline::check(repository_root)?;
        }
        "source-structure-check" => {
            source_structure::check(repository_root)?;
        }
        "verify" => {
            documentation_integrity::check(repository_root)?;
            golden_file_worldline::check(repository_root)?;
            protocol_conformance::check(repository_root)?;
            source_structure::check(repository_root)?;
        }
        _ => return Err(TaskError::UnknownCommand(command)),
    }
    Ok(())
}

fn refuse_extra(arguments: &mut impl Iterator<Item = OsString>) -> Result<(), TaskError> {
    if let Some(extra) = arguments.next() {
        let extra = extra
            .into_string()
            .map_err(|_| TaskError::InvalidExtraArgumentEncoding)?;
        return Err(TaskError::UnexpectedArgument(extra));
    }
    Ok(())
}

fn repository_root() -> Result<&'static Path, TaskError> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or(TaskError::RepositoryRoot)
}

//! Runtime laws for the enforced resource-profile test launcher.
//!
//! Every law drives the real `xtask` executable against a probe test in this
//! executable. The launcher marks a profiled child with one environment
//! variable; a probe misbehaves only under that marker, so ordinary
//! `cargo test` runs each probe as a trivially passing test.

#![cfg(all(feature = "repository-tasks", unix))]

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::hint::black_box;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::thread;

/// The marker the launcher sets in every profiled child.
const PROFILE_MARKER: &str = "KEEP_RESOURCE_PROFILE";
/// One ceiling shared by the reserving probe and the laws that declare it.
const CEILING_BYTES: usize = 536_870_912;
const CEILING: &str = "536870912";
const UNDECLARED: &str = "undeclared";
const GENEROUS_DEADLINE_MILLISECONDS: &str = "60000";

fn profiled() -> bool {
    env::var_os(PROFILE_MARKER).is_some()
}

#[test]
fn probe_passes_under_any_profile() {
    assert!(black_box(true));
}

#[test]
fn probe_fails_a_named_assertion_under_a_profile() {
    assert!(!profiled(), "resource-profile probe refusal 5d1c");
}

#[test]
fn probe_never_finishes_under_a_profile() {
    while profiled() {
        thread::park();
    }
}

#[test]
fn probe_reserves_its_whole_ceiling_under_a_profile() {
    let requested = if profiled() { CEILING_BYTES } else { 0 };
    let reserved = black_box(Vec::<u8>::with_capacity(requested));
    assert!(reserved.capacity() >= requested);
}

#[test]
fn probe_observes_only_the_reviewed_environment_under_a_profile() -> Result<(), io::Error> {
    let observed = env::vars_os()
        .map(|(name, _value)| name)
        .collect::<BTreeSet<_>>();
    let reviewed = ["LC_ALL", PROFILE_MARKER, "PATH", "TMPDIR"]
        .into_iter()
        .map(OsString::from)
        .collect::<BTreeSet<_>>();
    assert!(
        !profiled() || observed == reviewed,
        "profiled environment is {observed:?}, expected {reviewed:?}"
    );
    let scratch = env::temp_dir();
    let entries = fs::read_dir(&scratch)?.count();
    assert!(
        !profiled() || entries == 0,
        "profiled scratch directory already holds {entries} entries"
    );
    let residue = scratch.join(format!(
        "keep-resource-profile-probe-{}",
        std::process::id()
    ));
    fs::write(&residue, b"residue")?;
    if !profiled() {
        fs::remove_file(&residue)?;
    }
    Ok(())
}

#[test]
fn a_test_past_its_deadline_is_stopped_and_names_the_limit() -> Result<(), io::Error> {
    let output = launch("250", UNDECLARED, "probe_never_finishes_under_a_profile")?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: test `probe_never_finishes_under_a_profile` exceeded its 250ms deadline\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    Ok(())
}

#[test]
fn a_zero_deadline_is_refused_before_any_launch() -> Result<(), io::Error> {
    let output = launch("0", UNDECLARED, "probe_passes_under_any_profile")?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: resource-profile deadline `0` is not a positive millisecond count\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

/// The reservation equals the ceiling, and the executable's own mappings
/// already occupy address space, so the request cannot fit: Linux refuses it.
#[cfg(target_os = "linux")]
#[test]
fn a_test_reserving_its_whole_ceiling_is_rejected_and_names_the_limit() -> Result<(), io::Error> {
    let output = launch(
        GENEROUS_DEADLINE_MILLISECONDS,
        CEILING,
        "probe_reserves_its_whole_ceiling_under_a_profile",
    )?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: test `probe_reserves_its_whole_ceiling_under_a_profile` exceeded its \
         536870912-byte address-space ceiling\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn an_admitted_test_runs_under_a_declared_ceiling() -> Result<(), io::Error> {
    let output = launch(
        GENEROUS_DEADLINE_MILLISECONDS,
        CEILING,
        "probe_passes_under_any_profile",
    )?;

    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
#[test]
fn a_declared_ceiling_is_refused_where_it_cannot_be_enforced() -> Result<(), io::Error> {
    let output = launch(
        GENEROUS_DEADLINE_MILLISECONDS,
        CEILING,
        "probe_passes_under_any_profile",
    )?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: a 536870912-byte address-space ceiling is not enforceable on this platform\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    Ok(())
}

/// The stage is the process that applies the ceiling, so it refuses by itself
/// even when something other than the launcher starts it.
#[cfg(not(target_os = "linux"))]
#[test]
fn the_stage_refuses_a_ceiling_it_cannot_apply() -> Result<(), io::Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["__resource-profile-stage", CEILING])
        .arg(env::current_exe()?)
        .output()?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: a 536870912-byte address-space ceiling is not enforceable on this platform\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

/// The stage lowers the hard limit, which an unprivileged process cannot
/// raise: a second stage under the first is refused by the operating system.
#[cfg(target_os = "linux")]
#[test]
fn a_descendant_cannot_raise_the_ceiling_it_inherited() -> Result<(), io::Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["__resource-profile-stage", CEILING])
        .arg(env!("CARGO_BIN_EXE_xtask"))
        .args(["__resource-profile-stage", "1073741824"])
        .arg(env::current_exe()?)
        .output()?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: the operating system refused a 1073741824-byte address-space ceiling: \
         Operation not permitted (os error 1)\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
#[test]
fn the_documentation_profile_is_refused_where_its_ceilings_cannot_be_enforced()
-> Result<(), io::Error> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("documentation-policy-profile")
        .output()?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: a 1073741824-byte address-space ceiling is not enforceable on this platform\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    Ok(())
}

#[test]
fn an_admitted_test_runs_silently_under_the_profile() -> Result<(), io::Error> {
    let output = launch(
        GENEROUS_DEADLINE_MILLISECONDS,
        UNDECLARED,
        "probe_passes_under_any_profile",
    )?;

    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    Ok(())
}

#[test]
fn a_name_that_selects_no_test_is_refused_instead_of_admitted() -> Result<(), io::Error> {
    let output = launch(GENEROUS_DEADLINE_MILLISECONDS, UNDECLARED, "probe_absent")?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: test `probe_absent` did not execute under its resource profile\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

#[test]
fn a_failing_test_stays_visible_through_the_profile() -> Result<(), io::Error> {
    let output = launch(
        GENEROUS_DEADLINE_MILLISECONDS,
        UNDECLARED,
        "probe_fails_a_named_assertion_under_a_profile",
    )?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);

    assert!(
        diagnostic.starts_with(
            "Error: test `probe_fails_a_named_assertion_under_a_profile` failed with exit \
             code 101\n"
        ),
        "unexpected diagnostic: {diagnostic}"
    );
    assert!(
        diagnostic.contains("resource-profile probe refusal 5d1c"),
        "the probe's assertion message is missing: {diagnostic}"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

#[test]
fn a_profiled_test_sees_a_cleared_environment_and_scratch_the_launcher_removes()
-> Result<(), io::Error> {
    let scratch_root = scratch_root("environment-law")?;
    let output = launcher(
        GENEROUS_DEADLINE_MILLISECONDS,
        UNDECLARED,
        "probe_observes_only_the_reviewed_environment_under_a_profile",
    )?
    .env("TMPDIR", &scratch_root)
    .env("KEEP_RESOURCE_PROFILE_AMBIENT", "must not reach the test")
    .output()?;
    let residue = fs::read_dir(&scratch_root)?.count();
    fs::remove_dir_all(&scratch_root)?;

    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(residue, 0, "the launcher left scratch state behind");
    Ok(())
}

fn launch(deadline: &str, ceiling: &str, test: &str) -> Result<Output, io::Error> {
    launcher(deadline, ceiling, test)?.output()
}

fn launcher(deadline: &str, ceiling: &str, test: &str) -> Result<Command, io::Error> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
        .arg("__resource-profile-launch")
        .arg(deadline)
        .arg(ceiling)
        .arg(env::current_exe()?)
        .arg(test);
    Ok(command)
}

fn scratch_root(label: &str) -> Result<PathBuf, io::Error> {
    let root = env::temp_dir().join(format!(
        "keep-resource-profile-{label}-{}",
        std::process::id()
    ));
    fs::create_dir(&root)?;
    Ok(root)
}

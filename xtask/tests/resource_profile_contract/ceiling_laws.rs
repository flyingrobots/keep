//! Laws for the address-space ceiling and the stage process that applies it.

use std::env;
use std::io;
use std::process::Command;

use super::{CEILING, GENEROUS_DEADLINE_MILLISECONDS, launch};

#[cfg(target_os = "linux")]
const RAISED_CEILING: &str = "1073741824";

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

/// The stage is the process that applies the ceiling, so it refuses by itself
/// even when something other than the launcher starts it.
#[cfg(not(target_os = "linux"))]
#[test]
fn the_stage_refuses_a_ceiling_it_cannot_apply() -> Result<(), io::Error> {
    let output = staged(&[CEILING])?.output()?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: a 536870912-byte address-space ceiling is not enforceable on this platform\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

/// The stage lowers the hard limit, which an unprivileged process cannot
/// raise: a second stage under the first is refused by the operating system.
/// Were only the soft limit lowered, the second stage would succeed and run
/// the one harmless probe every chain ends in.
#[cfg(target_os = "linux")]
#[test]
fn a_descendant_cannot_raise_the_ceiling_it_inherited() -> Result<(), io::Error> {
    let output = staged(&[CEILING, RAISED_CEILING])?.output()?;

    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: the operating system refused a 1073741824-byte address-space ceiling: \
         Operation not permitted (os error 1)\n"
    );
    assert_eq!(output.status.code(), Some(1));
    Ok(())
}

/// The positive control for the law above: a second stage that keeps the
/// inherited ceiling is legal, so the chain reaches and runs its probe.
#[cfg(target_os = "linux")]
#[test]
fn a_descendant_may_keep_the_ceiling_it_inherited() -> Result<(), io::Error> {
    let output = staged(&[CEILING, CEILING])?.output()?;

    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("test probe_passes_under_any_profile ... ok"),
        "the staged probe did not run"
    );
    Ok(())
}

/// Chains one stage per ceiling and ends in exactly one harmless probe, so a
/// stage that wrongly succeeds can never run this whole executable.
fn staged(ceilings: &[&str]) -> Result<Command, io::Error> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    let mut first = true;
    for ceiling in ceilings {
        if !first {
            command.arg(env!("CARGO_BIN_EXE_xtask"));
        }
        command.args(["__resource-profile-stage", ceiling]);
        first = false;
    }
    command
        .arg(env::current_exe()?)
        .args(["--exact", "probe_passes_under_any_profile"]);
    Ok(command)
}

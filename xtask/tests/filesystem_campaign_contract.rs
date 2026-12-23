//! Subprocess-level contract for the filesystem campaign command.
//!
//! These laws hold on every host. Where images can be mounted they run a real
//! campaign; elsewhere the command must say that it skipped.

#![cfg(feature = "repository-tasks")]

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Output};

const SKIPPED: &str = "SKIPPED ext4: ";

#[test]
fn a_failed_campaign_leaves_no_image_and_no_mount() -> io::Result<()> {
    let output = in_empty_directory("failed", &["ext4", "--", "false"])?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.starts_with(SKIPPED) {
        assert_eq!(output.status.code(), Some(0), "{stderr}");
    } else {
        assert_eq!(output.status.code(), Some(1), "{stdout}");
        assert_eq!(stderr, "Error: campaign failed with exit code 1\n");
    }
    Ok(())
}

#[test]
fn a_required_kind_is_provided_or_refused_but_never_skipped() -> io::Result<()> {
    let output = in_empty_directory("required", &["ext4", "--required"])?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stdout.contains("SKIPPED"), "{stdout}");
    if output.status.success() {
        assert!(stdout.contains("observed TMPDIR: type=ext4 "), "{stdout}");
    } else {
        assert!(
            stderr.starts_with("Error: requested filesystem is unavailable: "),
            "{stderr}"
        );
    }
    Ok(())
}

/// Runs the command with its images below a new directory and requires that
/// directory to be empty and unmounted afterwards.
fn in_empty_directory(label: &str, arguments: &[&str]) -> io::Result<Output> {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "filesystem-campaign-{label}-{}",
        std::process::id()
    ));
    fs::create_dir(&directory)?;
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("filesystem-campaign")
        .args(arguments)
        .env("TMPDIR", &directory)
        .output()?;
    if cfg!(target_os = "linux") {
        let mounts = fs::read_to_string("/proc/self/mountinfo")?;
        assert!(!mounts.contains(&*directory.to_string_lossy()), "{mounts}");
    }
    // Fails unless the directory is empty, so it is also the assertion that
    // no image is left.
    fs::remove_dir(&directory)?;
    Ok(output)
}

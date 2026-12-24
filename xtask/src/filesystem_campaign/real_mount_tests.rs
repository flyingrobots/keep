//! This module owns the filesystem-campaign laws that need real mounts.
//!
//! Every law here is ignored in an ordinary run and passes `--required`, so
//! it runs or fails and never skips. The filesystem campaign CI job runs them
//! with the command in [`COMMAND`], one at a time: the signal law sends a
//! signal to this process, which every active child operation observes.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::campaign_placement::CampaignPlacement;
use super::error::FilesystemCampaignError as Error;
use super::filesystem_kind::FilesystemKind;
use super::image_workspace::ImageWorkspace;
use super::scratch_roots::ScratchRoots;
use super::{admit_then_start, provisioned_filesystem, run_in, system_tool};
use crate::bounded_process::{ProcessError, TerminationDeferral};

const COMMAND: &str = "cargo test --locked --package xtask --bin xtask \
                       filesystem_campaign::real_mount_tests -- --ignored --test-threads=1";
const WORKFLOW: &str = include_str!("../../../.github/workflows/ci.yml");
const LAWS: &str = include_str!("real_mount_tests.rs");
/// Longer than the unmount wait, so that a holder outlives it.
const HOLDER_WAIT: Duration = Duration::from_secs(40);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// One campaign's result, its report and the directory its image was below.
struct Campaign {
    outcome: Result<(), Error>,
    report: String,
    parent: PathBuf,
    elapsed: Duration,
}

impl Campaign {
    /// Runs `script` with `sh -c` in a new directory below `base`.
    fn run(
        base: &Path,
        label: &str,
        kind: &str,
        options: &[&str],
        script: &str,
    ) -> io::Result<Self> {
        let parent = base.join(format!("keep-real-{label}-{}", std::process::id()));
        fs::create_dir(&parent)?;
        let command = ["--", "sh", "-c", script];
        let required = [kind, "--required"];
        let arguments = required.iter().chain(options).chain(&command);
        let mut report = Vec::new();
        let started = Instant::now();
        let outcome = run_in(&parent, arguments.map(OsString::from), &mut report);
        Ok(Self {
            outcome,
            report: String::from_utf8_lossy(&report).into_owned(),
            parent,
            elapsed: started.elapsed(),
        })
    }

    /// The one workspace a refused release left below the parent.
    fn left_workspace(&self) -> io::Result<PathBuf> {
        let mut entries = fs::read_dir(&self.parent)?;
        let entry = entries
            .next()
            .ok_or_else(|| io::Error::other("nothing was left behind"))??;
        Ok(entry.path())
    }

    /// Requires that no image, mount or loop device is left.
    ///
    /// Removing the parent fails unless it is empty.
    fn require_nothing_left(&self) -> io::Result<()> {
        let parent = self.parent.to_string_lossy();
        assert_eq!(mounts_below(&self.parent)?, 0, "a mount is left: {parent}");
        let started = Instant::now();
        while loop_images()?.iter().any(|image| image.contains(&*parent)) {
            assert!(started.elapsed() < HOLDER_WAIT, "a loop device is left");
            thread::sleep(POLL_INTERVAL);
        }
        fs::remove_dir(&self.parent)
    }

    /// Follows the documented manual recovery of a left workspace.
    fn recover(&self) -> io::Result<()> {
        let workspace = self.left_workspace()?;
        let mount_point = workspace.join("m");
        let started = Instant::now();
        while mounts_below(&self.parent)? > 0 {
            let unmounted = system_tool::run_privileged("umount", [mount_point.as_os_str()]);
            assert!(
                started.elapsed() < HOLDER_WAIT,
                "recovery failed: {unmounted:?}"
            );
            thread::sleep(POLL_INTERVAL);
        }
        fs::remove_dir(&mount_point)?;
        fs::remove_file(workspace.join("image"))?;
        fs::remove_dir(&workspace)?;
        self.require_nothing_left()
    }
}

#[test]
fn the_campaign_job_runs_these_laws() {
    assert!(
        WORKFLOW.contains(&format!("        run: {COMMAND}\n")),
        "the workflow does not run `{COMMAND}`"
    );
    assert!(
        COMMAND.contains(module_path!().trim_start_matches("xtask::")),
        "the command selects another module than {}",
        module_path!()
    );
    assert_eq!(
        LAWS.matches("\n#[ignore = ").count(),
        12,
        "a law was added or removed"
    );
}

#[test]
#[ignore = "mounts images"]
fn a_used_campaign_leaves_nothing() -> io::Result<()> {
    let campaign = in_temporary("used", "touch \"$TMPDIR/case\"")?;

    assert!(campaign.outcome.is_ok(), "{:?}", campaign.outcome);
    assert!(campaign.report.contains("TMPDIR was used\n"));
    campaign.require_nothing_left()
}

#[test]
#[ignore = "mounts images"]
fn a_failed_campaign_leaves_nothing() -> io::Result<()> {
    let campaign = in_temporary("failed", "touch \"$TMPDIR/case\"; exit 7")?;

    assert!(
        matches!(
            campaign.outcome,
            Err(Error::CampaignFailed { code: Some(7) })
        ),
        "{:?}",
        campaign.outcome
    );
    campaign.require_nothing_left()
}

#[test]
#[ignore = "mounts images"]
fn every_kind_keeps_its_reservation_on_tmpfs() -> io::Result<()> {
    let shared_memory = Path::new("/dev/shm");
    let mounts = fs::read_to_string("/proc/self/mountinfo")?;
    assert!(
        mounts
            .lines()
            .any(|row| row.contains(" /dev/shm ") && row.contains(" - tmpfs ")),
        "/dev/shm is not tmpfs"
    );
    for kind in FilesystemKind::ALL.map(FilesystemKind::identifier) {
        let campaign = Campaign::run(shared_memory, kind, kind, &[], "touch \"$TMPDIR/case\"")?;

        campaign.require_nothing_left()?;
        assert!(campaign.outcome.is_ok(), "{kind}: {:?}", campaign.outcome);
    }
    Ok(())
}

/// What one request answered and whether it started its campaign.
type Placed = (Result<(), Error>, bool);

/// Requests Btrfs and then ext4 on a workspace whose image is ext4.
fn place_on_ext4(workspace: &ImageWorkspace) -> Result<[Placed; 2], Error> {
    provisioned_filesystem::make(FilesystemKind::Ext4, workspace)?;
    provisioned_filesystem::mount(FilesystemKind::Ext4, workspace)?;
    let roots = ScratchRoots::on(&workspace.image(), &workspace.mount_point());
    provisioned_filesystem::create_owned(&roots)?;
    let placement = CampaignPlacement::observe(workspace, &roots)?;
    Ok([FilesystemKind::Btrfs, FilesystemKind::Ext4].map(|kind| {
        let started = Cell::new(false);
        let start = || {
            started.set(true);
            Ok(())
        };
        let mounts = placement.mounts();
        let outcome = admit_then_start(kind, &roots, mounts, start, &mut Vec::new());
        (outcome, started.get())
    }))
}

#[test]
#[ignore = "mounts images"]
fn a_btrfs_request_on_a_mounted_ext4_never_starts() -> Result<(), Error> {
    let workspace = ImageWorkspace::create_in(&std::env::temp_dir())
        .map_err(|source| Error::io("prepare the test", source))?;
    let deferral = TerminationDeferral::begin("wrong-kind law")?;
    let placed = place_on_ext4(&workspace);
    let released = provisioned_filesystem::release(&workspace, &mut Vec::new());
    deferral.admit()?;
    assert!(released.is_ok(), "{released:?} after {placed:?}");
    let [(btrfs, btrfs_started), (ext4, ext4_started)] = placed?;

    assert!(
        matches!(&btrfs, Err(Error::Misplaced { observed, .. }) if observed.filesystem_type == "ext4"),
        "{btrfs:?}"
    );
    assert!(!btrfs_started, "the campaign started on ext4");
    assert!(ext4.is_ok(), "{ext4:?}");
    assert!(ext4_started, "the admitted campaign did not start");
    Ok(())
}

#[test]
#[ignore = "mounts images"]
fn a_mount_over_the_filesystem_is_refused_and_not_unmounted() -> io::Result<()> {
    let campaign = in_temporary(
        "covered",
        "m=\"${TMPDIR%/tmp}\" && sudo -n mount -t tmpfs tmpfs \"$m\" && \
         sudo -n install -d -m 0777 \"$m/scratch\" \"$m/tmp\" && touch \"$TMPDIR/case\"",
    )?;
    let mounts = mounts_below(&campaign.parent)?;
    if mounts > 0 {
        campaign.recover()?;
    }

    assert!(
        matches!(
            &campaign.outcome,
            Err(Error::Additional { primary, additional })
                if matches!(**primary, Error::ForeignMount(_))
                    && matches!(&**additional, Error::LeftBehind { source, .. }
                        if matches!(**source, Error::ForeignMount(_)))
        ),
        "{:?}",
        campaign.outcome
    );
    assert_eq!(mounts, 2, "a mount this command did not make was unmounted");
    Ok(())
}

#[test]
#[ignore = "mounts images"]
fn use_of_a_directory_that_covered_the_root_does_not_count() -> io::Result<()> {
    let elsewhere =
        std::env::temp_dir().join(format!("keep-real-elsewhere-{}", std::process::id()));
    fs::create_dir(&elsewhere)?;
    let script = format!(
        "sudo -n mount --bind '{}' \"$TMPDIR\" && touch \"$TMPDIR/case\" && \
         sudo -n umount \"$TMPDIR\" && touch \"$KEEP_TEST_SCRATCH_ROOT/other\"",
        elsewhere.display()
    );
    let campaign = Campaign::run(
        &std::env::temp_dir(),
        "bound",
        "ext4",
        &["--uses", "TMPDIR"],
        &script,
    )?;
    assert!(
        matches!(
            campaign.outcome,
            Err(Error::UnusedScratchRoots {
                required: Some("TMPDIR")
            })
        ),
        "{:?}",
        campaign.outcome
    );
    assert!(
        campaign
            .report
            .contains("the mount table changed during the campaign"),
        "{}",
        campaign.report
    );
    fs::remove_file(elsewhere.join("case"))?;
    fs::remove_dir(&elsewhere)?;
    campaign.require_nothing_left()
}

#[test]
#[ignore = "mounts images"]
fn a_replaced_root_directory_is_refused() -> io::Result<()> {
    let campaign = in_temporary(
        "replaced",
        "m=\"${TMPDIR%/tmp}\" && touch \"$TMPDIR/case\" && \
         sudo -n mv \"$TMPDIR\" \"$m/old\" && sudo -n install -d -m 0777 \"$TMPDIR\"",
    )?;

    assert!(
        matches!(
            campaign.outcome,
            Err(Error::MovedScratchRoot {
                variable: "TMPDIR",
                ..
            })
        ),
        "{:?}",
        campaign.outcome
    );
    campaign.require_nothing_left()
}

#[test]
#[ignore = "mounts images"]
fn a_process_left_in_the_campaigns_group_is_ended() -> io::Result<()> {
    let campaign = in_temporary("leftover", "cd \"$TMPDIR\" && touch case && { sleep 30 & }")?;
    if mounts_below(&campaign.parent)? > 0 {
        campaign.recover()?;
        assert!(campaign.outcome.is_ok(), "{:?}", campaign.outcome);
    }

    assert!(campaign.outcome.is_ok(), "{:?}", campaign.outcome);
    campaign.require_nothing_left()
}

#[test]
#[ignore = "mounts images"]
fn a_mount_kept_busy_outside_the_group_is_left_and_named() -> io::Result<()> {
    let campaign = in_temporary(
        "busy",
        "cd \"$TMPDIR\" && touch case && \
         ready=$({ setsid sh -c 'echo ready; exec sleep 20 >/dev/null' & }) && \
         test \"$ready\" = ready",
    )?;
    let workspace = campaign.left_workspace()?;
    let kept = workspace.join("image").exists() && mounts_below(&campaign.parent)? == 1;
    campaign.recover()?;

    assert!(
        matches!(
            &campaign.outcome,
            Err(Error::LeftBehind { path, source })
                if *path == workspace
                    && matches!(**source, Error::ToolFailed { program: "umount", .. })
        ),
        "{:?}",
        campaign.outcome
    );
    assert!(kept, "a busy mount lost its image");
    Ok(())
}

/// A user cannot kill a child of `sudo`, and one that outlives the release
/// acts on a workspace that is gone.
#[test]
#[ignore = "mounts images"]
fn a_privileged_tool_has_ended_when_its_run_returns() -> io::Result<()> {
    let marker = std::env::temp_dir().join(format!("keep-real-ended-{}", std::process::id()));
    let deferral = TerminationDeferral::begin("privileged law").map_err(io::Error::other)?;
    let process = OsString::from(std::process::id().to_string());
    let script = OsStr::new("kill -TERM \"$1\"; sleep 3; touch -- \"$2\"");
    let outcome = system_tool::run_privileged(
        "sh",
        [
            OsStr::new("-c"),
            script,
            OsStr::new("sh"),
            &process,
            marker.as_os_str(),
        ],
    );
    let ended = marker.exists();
    // Another thread records the signal, perhaps later than the tool ends.
    let sent = Instant::now();
    let interrupted = loop {
        let admitted = deferral.admit();
        if admitted.is_err() || sent.elapsed() >= HOLDER_WAIT {
            break admitted;
        }
        thread::sleep(POLL_INTERVAL);
    };
    let removed = system_tool::run_privileged("rm", [marker.as_os_str()]);

    assert!(ended, "the tool was still running: {outcome:?}");
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(
        matches!(interrupted, Err(ProcessError::Interrupted { .. })),
        "the signal was lost"
    );
    assert!(removed.is_ok(), "{removed:?}");
    Ok(())
}

/// The deadline that ended the process, whatever its cleanup then met.
fn primary_timeout(error: &ProcessError) -> Option<Duration> {
    match error {
        ProcessError::Additional { primary, .. } | ProcessError::Cleanup { primary, .. } => {
            primary_timeout(primary)
        }
        ProcessError::Timeout { duration, .. } => Some(*duration),
        _ => None,
    }
}

/// The check whether `sudo` works at all runs before there is anything to
/// release, so it may stop waiting.
#[test]
#[ignore = "mounts images"]
fn a_privileged_check_stops_waiting_at_its_deadline() {
    let started = Instant::now();
    let deadline = Duration::from_millis(200);
    let outcome = system_tool::check_privileged("sleep", ["30"], deadline);

    assert!(
        matches!(
            outcome,
            Err(Error::Process(ref error)) if primary_timeout(error) == Some(deadline)
        ),
        "{outcome:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
#[ignore = "mounts images"]
fn a_first_signal_ends_the_campaign_and_releases_everything() -> io::Result<()> {
    let campaign = in_temporary(
        "signal",
        "cd \"$TMPDIR\" && touch case && kill -TERM $PPID && sleep 30",
    )?;

    assert!(
        matches!(
            campaign.outcome,
            Err(Error::Process(ProcessError::Interrupted {
                signal: "SIGTERM",
                ..
            }))
        ),
        "{:?}",
        campaign.outcome
    );
    assert!(campaign.elapsed < Duration::from_secs(30));
    campaign.require_nothing_left()
}

fn in_temporary(label: &str, script: &str) -> io::Result<Campaign> {
    Campaign::run(&std::env::temp_dir(), label, "ext4", &[], script)
}

fn mounts_below(parent: &Path) -> io::Result<usize> {
    let table = fs::read_to_string("/proc/self/mountinfo")?;
    let below = format!(" {}/", parent.display());
    Ok(table.lines().filter(|row| row.contains(&below)).count())
}

/// The backing file of every attached loop device.
fn loop_images() -> io::Result<Vec<String>> {
    let mut images = Vec::new();
    for device in fs::read_dir("/sys/block")? {
        match fs::read_to_string(device?.path().join("loop/backing_file")) {
            Ok(image) => images.push(image),
            Err(source) if source.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(source),
        }
    }
    Ok(images)
}

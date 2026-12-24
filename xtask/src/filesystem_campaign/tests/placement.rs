//! This module owns the laws on where a campaign runs and which roots it used.

use std::fs;
use std::io;
use std::path::Path;

use super::super::campaign_placement::require_use;
use super::super::error::FilesystemCampaignError as Error;
use super::super::filesystem_kind::FilesystemKind;
use super::super::held_directory::HeldDirectory;
#[cfg(target_os = "linux")]
use super::super::mount_observation::MountObservation;
use super::super::mount_observation::mount_table_path;
use super::{MOUNT_POINT, marked_roots, mounted, place, scratch_directory, test_io};

const OTHER_MOUNT: &str = "/";

#[test]
fn a_btrfs_campaign_on_ext4_fails_before_its_first_case() -> io::Result<()> {
    let ext4 = mounted("ext4", MOUNT_POINT, "rw")?;
    let (outcome, started) = place(FilesystemKind::Btrfs, &[ext4.clone(), ext4]);

    assert!(!started, "the campaign started on the wrong filesystem");
    assert!(
        matches!(
            &outcome,
            Err(Error::Misplaced { variable: "KEEP_TEST_SCRATCH_ROOT", requested: FilesystemKind::Btrfs, observed, .. })
                if observed.filesystem_type == "ext4"
        ),
        "observed {outcome:?}"
    );
    Ok(())
}

#[test]
fn the_crash_matrix_root_alone_on_another_filesystem_is_refused() -> io::Result<()> {
    let mounts = [
        mounted("btrfs", MOUNT_POINT, "rw")?,
        mounted("ext4", MOUNT_POINT, "rw")?,
    ];
    let (outcome, started) = place(FilesystemKind::Btrfs, &mounts);

    assert!(!started, "the campaign started with one misplaced root");
    assert!(
        matches!(
            outcome,
            Err(Error::Misplaced {
                variable: "TMPDIR",
                ..
            })
        ),
        "observed {outcome:?}"
    );
    Ok(())
}

#[test]
fn the_hosts_own_filesystem_of_the_requested_kind_is_refused() -> io::Result<()> {
    let host = mounted("ext4", OTHER_MOUNT, "rw")?;
    let (outcome, started) = place(FilesystemKind::Ext4, &[host.clone(), host]);

    assert!(!started, "the campaign started on the host's filesystem");
    assert!(
        matches!(&outcome, Err(Error::Misplaced { observed, .. }) if observed.to_string().contains(" mount-point=/ ")),
        "observed {outcome:?}"
    );
    Ok(())
}

#[test]
fn another_image_at_the_mount_point_is_refused() -> io::Result<()> {
    let mut other = mounted("ext4", MOUNT_POINT, "rw")?;
    other.image = Some(String::from("/tmp/another-image"));
    let (outcome, started) = place(FilesystemKind::Ext4, &[other.clone(), other]);

    assert!(!started, "the campaign started on another image");
    assert!(
        matches!(outcome, Err(Error::Misplaced { .. })),
        "observed {outcome:?}"
    );
    Ok(())
}

#[test]
fn btrfs_without_copy_on_write_is_not_the_default_kind() -> io::Result<()> {
    let altered = mounted("btrfs", MOUNT_POINT, "rw,nodatasum,nodatacow,subvolid=5")?;
    let (outcome, started) = place(FilesystemKind::Btrfs, &[altered.clone(), altered]);

    assert!(!started, "the campaign started without copy-on-write");
    assert!(
        matches!(outcome, Err(Error::Misplaced { .. })),
        "observed {outcome:?}"
    );
    Ok(())
}

#[test]
fn each_kind_on_its_own_mount_starts_the_campaign() -> io::Result<()> {
    for kind in FilesystemKind::ALL {
        let mount = mounted(kind.identifier(), MOUNT_POINT, "rw")?;
        let (outcome, started) = place(kind, &[mount.clone(), mount]);

        assert!(outcome.is_ok(), "observed {outcome:?} for {kind:?}");
        assert!(started, "{kind:?} did not start");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_directory_is_observed_on_the_mount_that_holds_it() -> io::Result<()> {
    let observed = HeldDirectory::open(Path::new("/proc/self"))?.mount()?;

    assert_eq!(observed.filesystem_type, "proc");
    assert!(!MountObservation::at_or_below(Path::new("/proc"))?.is_empty());
    assert!(MountObservation::at_or_below(Path::new("/proc/self"))?.is_empty());
    Ok(())
}

#[test]
fn mount_points_are_compared_in_the_mount_tables_spelling() {
    assert_eq!(
        mount_table_path(Path::new("/tmp/a b\\c\td\ne")),
        "/tmp/a\\040b\\134c\\011d\\012e"
    );
}

#[test]
fn a_campaign_has_to_use_the_root_it_names_or_any_when_it_names_none() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let (roots, held) = marked_roots(directory.path())?;
    let unused = require_use(&held, &roots, None, &mut Vec::new());
    fs::write(directory.path().join("tmp/case"), b"").map_err(test_io)?;
    let mut report = Vec::new();
    let any = require_use(&held, &roots, None, &mut report);
    let named = require_use(&held, &roots, Some("TMPDIR"), &mut Vec::new());
    let other = Some("KEEP_TEST_SCRATCH_ROOT");
    let wrong = require_use(&held, &roots, other, &mut Vec::new());
    directory.close().map_err(test_io)?;

    assert!(
        matches!(unused, Err(Error::UnusedScratchRoots { required: None })),
        "observed {unused:?}"
    );
    assert!(any.is_ok(), "observed {any:?}");
    assert!(named.is_ok(), "observed {named:?}");
    assert!(
        matches!(&wrong, Err(Error::UnusedScratchRoots { required }) if *required == other),
        "observed {wrong:?}"
    );
    assert_eq!(
        String::from_utf8_lossy(&report),
        "KEEP_TEST_SCRATCH_ROOT was not used\nTMPDIR was used\n"
    );
    Ok(())
}

#[test]
fn use_of_another_directory_at_the_same_path_does_not_count() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let (roots, held) = marked_roots(directory.path())?;
    let path = directory.path().join("tmp");
    fs::rename(&path, directory.path().join("admitted")).map_err(test_io)?;
    fs::create_dir(&path).map_err(test_io)?;
    fs::write(path.join("case"), b"").map_err(test_io)?;
    let outcome = require_use(&held, &roots, Some("TMPDIR"), &mut Vec::new());
    let [_, admitted] = held;
    let replaced = HeldDirectory::open(&path).map_err(test_io)?;
    directory.close().map_err(test_io)?;

    assert!(
        matches!(outcome, Err(Error::UnusedScratchRoots { .. })),
        "observed {outcome:?}"
    );
    assert!(!replaced.is_same_as(&admitted), "the directory was reused");
    Ok(())
}

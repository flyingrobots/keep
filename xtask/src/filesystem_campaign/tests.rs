//! This module owns the filesystem-campaign laws that need no privileges.
//!
//! Mount rows are written in the `/proc/self/mountinfo` form of proc(5).

use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use super::campaign_request::{CampaignCommand, CampaignRequest, Requirement};
use super::error::{FilesystemCampaignError as Error, Unavailability};
use super::filesystem_kind::FilesystemKind;
use super::image_workspace::ImageWorkspace;
use super::mount_observation::{MountObservation, mount_table_path};
use super::scratch_roots::ScratchRoots;
use super::{admit_then_start, require_use, settle, with_cleanup};
use crate::test_directory::TestDirectory;

const MOUNT_POINT: &str = "/tmp/keep-fs-1-0/m";
const OTHER_MOUNT: &str = "/";

fn mounted(filesystem: &str, mount_point: &str, options: &str) -> io::Result<MountObservation> {
    let row = format!(
        "90 26 7:0 / {mount_point} rw,nosuid,nodev,relatime shared:7 - {filesystem} /dev/loop0 \
         {options}"
    );
    MountObservation::parse(&row).ok_or_else(|| io::Error::other("row is not admitted"))
}

/// Requests `kind` where `observe` answers, and tells whether it started.
fn place(
    kind: FilesystemKind,
    observe: impl Fn(&Path) -> io::Result<MountObservation>,
) -> (Result<(), Error>, bool) {
    let started = Cell::new(false);
    let roots = ScratchRoots::on(Path::new(MOUNT_POINT));
    let start = || {
        started.set(true);
        Ok(())
    };
    let outcome = admit_then_start(kind, &roots, observe, start, &mut Vec::new());
    (outcome, started.get())
}

#[test]
fn a_btrfs_campaign_on_ext4_fails_before_its_first_case() {
    let (outcome, started) = place(FilesystemKind::Btrfs, |_| {
        mounted("ext4", MOUNT_POINT, "rw")
    });

    assert!(!started, "the campaign started on the wrong filesystem");
    assert!(
        matches!(
            &outcome,
            Err(Error::Misplaced { variable: "KEEP_TEST_SCRATCH_ROOT", requested: FilesystemKind::Btrfs, observed, .. })
                if observed.filesystem_type == "ext4"
        ),
        "observed {outcome:?}"
    );
}

#[test]
fn the_crash_matrix_root_alone_on_another_filesystem_is_refused() {
    let (outcome, started) = place(FilesystemKind::Btrfs, |path| {
        let filesystem = if path.ends_with("tmp") {
            "ext4"
        } else {
            "btrfs"
        };
        mounted(filesystem, MOUNT_POINT, "rw")
    });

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
}

#[test]
fn the_hosts_own_filesystem_of_the_requested_kind_is_refused() {
    let (outcome, started) = place(FilesystemKind::Ext4, |_| mounted("ext4", OTHER_MOUNT, "rw"));

    assert!(!started, "the campaign started on the host's filesystem");
    assert!(
        matches!(&outcome, Err(Error::Misplaced { observed, .. }) if observed.mount_point == "/"),
        "observed {outcome:?}"
    );
}

#[test]
fn btrfs_without_copy_on_write_is_not_the_default_kind() {
    let (outcome, started) = place(FilesystemKind::Btrfs, |_| {
        mounted("btrfs", MOUNT_POINT, "rw,nodatasum,nodatacow,subvolid=5")
    });

    assert!(!started, "the campaign started without copy-on-write");
    assert!(
        matches!(outcome, Err(Error::Misplaced { .. })),
        "observed {outcome:?}"
    );
}

#[test]
fn each_kind_on_its_own_mount_starts_the_campaign() {
    for kind in FilesystemKind::ALL {
        let (outcome, started) = place(kind, |_| mounted(kind.identifier(), MOUNT_POINT, "rw"));

        assert!(outcome.is_ok(), "observed {outcome:?} for {kind:?}");
        assert!(started, "{kind:?} did not start");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_directory_is_observed_on_the_mount_that_holds_it() -> io::Result<()> {
    let observed = MountObservation::of_directory(Path::new("/proc/self"))?;

    assert_eq!(observed.filesystem_type, "proc");
    assert_eq!(observed.mount_point, "/proc");
    assert!(MountObservation::exists_at(Path::new("/proc"))?);
    assert!(!MountObservation::exists_at(Path::new("/proc/self"))?);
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
fn a_campaign_that_uses_no_scratch_root_is_refused() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let roots = marked_roots(directory.path())?;
    let unused = require_use(&roots, &mut Vec::new());
    fs::write(directory.path().join("tmp/case"), b"").map_err(test_io)?;
    let mut report = Vec::new();
    let used = require_use(&roots, &mut report);
    directory.close().map_err(test_io)?;

    assert!(
        matches!(unused, Err(Error::UnusedScratchRoots)),
        "observed {unused:?}"
    );
    assert!(used.is_ok(), "observed {used:?}");
    assert_eq!(
        String::from_utf8_lossy(&report),
        "KEEP_TEST_SCRATCH_ROOT was not used\nTMPDIR was used\n"
    );
    Ok(())
}

#[test]
fn an_unavailable_kind_is_an_explicit_skip_only_when_it_is_optional() -> Result<(), Error> {
    let mut report = Vec::new();
    let missing = || {
        Err(Error::Unavailable(Unavailability::MissingTool(
            "mkfs.btrfs",
        )))
    };
    settle(&request(Requirement::Optional), missing(), &mut report)?;
    let required = settle(&request(Requirement::Required), missing(), &mut Vec::new());

    assert_eq!(
        String::from_utf8_lossy(&report),
        "SKIPPED btrfs: mkfs.btrfs is not installed; nothing was tested\n"
    );
    assert!(
        matches!(
            required,
            Err(Error::Unavailable(Unavailability::MissingTool(
                "mkfs.btrfs"
            )))
        ),
        "observed {required:?}"
    );
    Ok(())
}

#[test]
fn a_failed_optional_campaign_is_never_reported_as_skipped() {
    let mut report = Vec::new();
    let failed = settle(
        &request(Requirement::Optional),
        Err(Error::CampaignFailed { code: Some(101) }),
        &mut report,
    );

    assert!(
        matches!(failed, Err(Error::CampaignFailed { code: Some(101) })),
        "observed {failed:?}"
    );
    assert!(report.is_empty());
}

#[test]
fn a_cleanup_failure_is_reported_beside_the_campaign_failure() {
    let combined = with_cleanup(
        Err(Error::CampaignFailed { code: Some(1) }),
        Err(Error::io("remove it", io::Error::other("busy"))),
    );

    assert_eq!(
        combined.map_err(|error| error.to_string()),
        Err(String::from(
            "campaign failed with exit code 1; additionally cannot remove it: busy"
        ))
    );
}

#[test]
fn only_a_listed_driver_is_registered() {
    let drivers = "nodev\tproc\n\text3\n\text4\nnodev\tbtrfs_like\n";

    assert!(FilesystemKind::Ext4.is_registered(drivers));
    assert!(!FilesystemKind::Ext2.is_registered(drivers));
    assert!(!FilesystemKind::Btrfs.is_registered(drivers));
}

#[test]
fn removing_a_workspace_takes_exactly_what_it_made() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let neighbour = directory.path().join("neighbour");
    fs::write(&neighbour, b"kept").map_err(test_io)?;
    let workspace = ImageWorkspace::create_in(directory.path()).map_err(test_io)?;
    workspace.populate(4_096).map_err(test_io)?;
    let reserved = fs::metadata(workspace.image()).map_err(test_io)?.len();
    workspace.remove().map_err(test_io)?;
    let left = entry_names(directory.path())?;
    directory.close().map_err(test_io)?;

    assert_eq!(reserved, 4_096);
    assert_eq!(left, ["neighbour", "scratch", "tmp"]);
    Ok(())
}

#[test]
fn an_image_whose_space_went_back_to_the_host_is_refused() -> Result<(), Error> {
    const BYTES: u64 = 1_048_576;
    let directory = scratch_directory()?;
    let workspace = ImageWorkspace::create_in(directory.path()).map_err(test_io)?;
    workspace.populate(BYTES).map_err(test_io)?;
    let whole = workspace.require_reserved(BYTES);
    // The length stays and the blocks are gone, as after a discard.
    let image = fs::File::create(workspace.image()).map_err(test_io)?;
    image.set_len(BYTES).map_err(test_io)?;
    let discarded = workspace.require_reserved(BYTES);
    drop(image);
    workspace.remove().map_err(test_io)?;
    directory.close().map_err(test_io)?;

    assert!(whole.is_ok(), "{whole:?}");
    assert!(discarded.is_err(), "an image without its blocks passed");
    Ok(())
}

#[test]
fn a_mount_point_that_is_not_empty_stops_removal_and_keeps_every_file() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let workspace = ImageWorkspace::create_in(directory.path()).map_err(test_io)?;
    workspace.populate(4_096).map_err(test_io)?;
    let foreign = workspace.mount_point().join("foreign");
    fs::write(&foreign, b"kept").map_err(test_io)?;
    let removal = workspace.remove();
    let kept = foreign.exists() && workspace.image().exists();
    directory.close().map_err(test_io)?;

    assert_eq!(
        removal.map_err(|source| source.kind()),
        Err(io::ErrorKind::DirectoryNotEmpty)
    );
    assert!(kept, "a refused removal deleted a file");
    Ok(())
}

#[test]
fn requests_name_a_kind_then_an_optional_requirement_and_command() -> Result<(), Error> {
    let parsed = parse(&[
        "ext4",
        "--required",
        "--",
        "cargo",
        "test",
        "--",
        "--required",
    ])?;

    assert_eq!(
        parsed,
        CampaignRequest {
            kind: FilesystemKind::Ext4,
            requirement: Requirement::Required,
            command: Some(CampaignCommand {
                program: "cargo".into(),
                arguments: ["test", "--", "--required"].map(OsString::from).into(),
            }),
        }
    );
    assert_eq!(parse(&["btrfs"])?, request(Requirement::Optional));
    Ok(())
}

#[test]
fn malformed_requests_are_refused() {
    for arguments in [&[][..], &["ext4", "--"], &["ext4", "cargo"]] {
        let result = parse(arguments);
        assert!(matches!(result, Err(Error::Usage)), "observed {result:?}");
    }
    let unknown = parse(&["xfs"]);
    assert!(
        matches!(&unknown, Err(Error::UnknownKind(kind)) if kind == "xfs"),
        "observed {unknown:?}"
    );
}

fn parse(arguments: &[&str]) -> Result<CampaignRequest, Error> {
    CampaignRequest::parse(arguments.iter().map(OsString::from))
}

const fn request(requirement: Requirement) -> CampaignRequest {
    CampaignRequest {
        kind: FilesystemKind::Btrfs,
        requirement,
        command: None,
    }
}

/// An owned directory holding an empty `scratch` and an empty `tmp`.
fn scratch_directory() -> Result<TestDirectory, Error> {
    let directory = TestDirectory::create("filesystem-campaign").map_err(test_io)?;
    for name in ["scratch", "tmp"] {
        fs::create_dir(directory.path().join(name)).map_err(test_io)?;
    }
    Ok(directory)
}

fn marked_roots(mount_point: &Path) -> Result<ScratchRoots, Error> {
    let roots = ScratchRoots::on(mount_point);
    roots.mark_unused().map_err(test_io)?;
    Ok(roots)
}

fn entry_names(directory: &Path) -> Result<Vec<OsString>, Error> {
    let mut names = fs::read_dir(directory)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect::<io::Result<Vec<_>>>()
        })
        .map_err(test_io)?;
    names.sort_unstable();
    Ok(names)
}

const fn test_io(source: io::Error) -> Error {
    Error::io("prepare the test", source)
}

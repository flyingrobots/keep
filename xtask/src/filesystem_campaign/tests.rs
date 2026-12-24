//! This module owns the filesystem-campaign laws that need no privileges.
//!
//! Mount rows are written in the `/proc/self/mountinfo` form of proc(5).

use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::path::Path;

use super::campaign_request::{CampaignCommand, CampaignRequest, Requirement};
use super::error::{FilesystemCampaignError as Error, Unavailability};
use super::filesystem_kind::FilesystemKind;
use super::held_directory::HeldDirectory;
use super::image_workspace::{ImageWorkspace, allocated_bytes};
use super::mount_observation::{MountObservation, mount_table_path};
use super::provisioned_filesystem::{refused_mount, report_other_workspaces, sole_own_mount};
use super::scratch_roots::ScratchRoots;
use super::{admit_then_start, settle, with_cleanup, with_interruption};
use crate::bounded_process::ProcessError;
use crate::test_directory::TestDirectory;

#[path = "tests/placement.rs"]
mod placement;

const MOUNT_POINT: &str = "/tmp/keep-fs-1-0/m";
const IMAGE: &str = "/tmp/keep-fs-1-0/image";

fn mounted(filesystem: &str, mount_point: &str, options: &str) -> io::Result<MountObservation> {
    let row = format!(
        "90 26 7:0 / {mount_point} rw,nosuid,nodev,relatime shared:7 - {filesystem} /dev/loop0 \
         {options}"
    );
    let mut mount =
        MountObservation::parse(&row).ok_or_else(|| io::Error::other("row is not admitted"))?;
    mount.image = Some(IMAGE.to_owned());
    Ok(mount)
}

/// Requests `kind` where the roots are on `mounts`, and tells whether it started.
fn place(kind: FilesystemKind, mounts: &[MountObservation; 2]) -> (Result<(), Error>, bool) {
    let started = Cell::new(false);
    let roots = ScratchRoots::on(Path::new(IMAGE), Path::new(MOUNT_POINT));
    let start = || {
        started.set(true);
        Ok(())
    };
    let outcome = admit_then_start(kind, &roots, mounts, start, &mut Vec::new());
    (outcome, started.get())
}

#[test]
fn only_the_campaigns_own_mount_may_be_unmounted() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let workspace = ImageWorkspace::create_in(directory.path()).map_err(test_io)?;
    let place = mount_table_path(&workspace.mount_point());
    let mut own = mounted("ext4", &place, "rw").map_err(test_io)?;
    own.image = Some(workspace.image().to_string_lossy().into_owned());
    let foreign = mounted("ext4", &place, "rw").map_err(test_io)?;
    let below = mounted("ext4", &format!("{place}/tmp"), "rw").map_err(test_io)?;
    let alone = sole_own_mount(vec![own.clone()], &workspace);
    let refused = [
        vec![foreign.clone()],
        vec![own.clone(), foreign],
        vec![own.clone(), below],
        vec![own.clone(), own.clone()],
    ]
    .map(|mounts| sole_own_mount(mounts, &workspace));
    workspace.remove().map_err(test_io)?;
    directory.close().map_err(test_io)?;

    assert_eq!(alone?, Some(own));
    for outcome in refused {
        assert!(
            matches!(outcome, Err(Error::ForeignMount(_))),
            "observed {outcome:?}"
        );
    }
    Ok(())
}

#[test]
fn other_workspaces_are_named_and_kept() -> Result<(), Error> {
    let directory = scratch_directory()?;
    let left = directory.path().join("keep-fs-1\n-0");
    fs::create_dir(&left).map_err(test_io)?;
    let workspace = ImageWorkspace::create_in(directory.path()).map_err(test_io)?;
    let mut report = Vec::new();
    report_other_workspaces(&workspace, &mut report)?;
    workspace.remove().map_err(test_io)?;
    let kept = left.is_dir();
    directory.close().map_err(test_io)?;

    let report = String::from_utf8_lossy(&report);
    assert_eq!(report.lines().count(), 1, "{report}");
    assert!(
        report.contains("/keep-fs-1\\n-0, which another campaign"),
        "{report}"
    );
    assert!(kept, "another workspace was removed");
    Ok(())
}

#[test]
fn a_refused_sudo_is_reported_with_its_reason() -> Result<(), Error> {
    let mut report = Vec::new();
    let reason = String::from("sudo: a password is required");
    let refused = Err(Error::Unavailable(Unavailability::NoPrivilege(reason)));
    settle(&request(Requirement::Optional), refused, &mut report)?;

    assert_eq!(
        String::from_utf8_lossy(&report),
        "SKIPPED btrfs: sudo -n is refused: sudo: a password is required; nothing was tested\n"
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
fn a_block_count_that_overflows_is_not_enough_space() {
    let overflowing = allocated_bytes(u64::MAX);

    assert_eq!(allocated_bytes(8).ok(), Some(4_096));
    assert!(
        matches!(&overflowing, Err(error) if error.kind() == io::ErrorKind::InvalidData),
        "{overflowing:?}"
    );
}

#[test]
fn an_interrupted_campaign_is_never_a_skip() {
    let missing = Error::Unavailable(Unavailability::MissingTool("mkfs.btrfs"));
    let interrupted = Error::Process(ProcessError::Interrupted {
        program: "filesystem campaign",
        signal: "SIGTERM",
    });
    let mut report = Vec::new();
    let outcome = with_interruption(Err(missing), Err(interrupted));
    let settled = settle(&request(Requirement::Optional), outcome, &mut report);

    assert!(
        matches!(
            settled,
            Err(Error::Process(ProcessError::Interrupted {
                signal: "SIGTERM",
                ..
            }))
        ),
        "{settled:?}"
    );
    assert_eq!(String::from_utf8_lossy(&report), "");
}

/// The driver is not registered before its first use, whatever fails first.
#[test]
fn a_mount_that_fails_for_another_reason_is_not_a_missing_driver() {
    let no_loop_device = Error::ToolFailed {
        program: "mount",
        code: Some(32),
        diagnostic: String::from("mount: /m: failed to setup loop device for /image."),
    };
    let outcome = refused_mount(
        FilesystemKind::Btrfs,
        Path::new("/m"),
        no_loop_device,
        || Ok(String::from("\text4\n")),
    );

    assert!(matches!(outcome, Error::ToolFailed { .. }), "{outcome:?}");
}

#[test]
fn a_path_that_reads_like_the_refusal_is_not_a_missing_driver() {
    let mount_point = "/a: unknown filesystem type 'btrfs'./m";
    let failed = Error::ToolFailed {
        program: "mount",
        code: Some(32),
        diagnostic: format!("mount: {mount_point}: failed to setup loop device for /image."),
    };
    let place = Path::new(mount_point);
    let outcome = refused_mount(FilesystemKind::Btrfs, place, failed, || Ok(String::new()));

    assert!(matches!(outcome, Error::ToolFailed { .. }), "{outcome:?}");
}

#[test]
fn only_a_completed_refusal_is_a_missing_driver() {
    let interrupted = || {
        Error::Process(ProcessError::Interrupted {
            program: "mount",
            signal: "SIGTERM",
        })
    };
    let refused = || Error::ToolFailed {
        program: "mount",
        code: Some(32),
        diagnostic: String::from("mount: /m: unknown filesystem type 'btrfs'."),
    };
    let drivers = || Ok(String::from("nodev\ttmpfs\n\text4\n"));
    let unreadable = || Err(io::Error::other("the driver table is unreadable"));
    let stopped = refused_mount(
        FilesystemKind::Btrfs,
        Path::new("/m"),
        interrupted(),
        drivers,
    );
    let kept = refused_mount(
        FilesystemKind::Btrfs,
        Path::new("/m"),
        interrupted(),
        unreadable,
    );
    let unknown = refused_mount(
        FilesystemKind::Btrfs,
        Path::new("/m"),
        refused(),
        unreadable,
    );
    let missing = refused_mount(FilesystemKind::Btrfs, Path::new("/m"), refused(), drivers);
    let other = refused_mount(FilesystemKind::Ext4, Path::new("/m"), refused(), drivers);

    for outcome in [stopped, kept] {
        assert!(
            matches!(
                outcome,
                Error::Process(ProcessError::Interrupted {
                    program: "mount",
                    signal: "SIGTERM",
                })
            ),
            "{outcome:?}"
        );
    }
    assert!(
        matches!(&unknown, Error::Io { action: "read the registered filesystem drivers", source }
            if source.kind() == io::ErrorKind::Other),
        "{unknown:?}"
    );
    assert!(
        matches!(missing, Error::Unavailable(Unavailability::MissingDriver)),
        "{missing:?}"
    );
    assert!(matches!(other, Error::ToolFailed { .. }), "{other:?}");
}

/// Such a path can be spelled like another one in the mount table.
#[test]
fn a_workspace_path_without_an_exact_spelling_is_refused() -> Result<(), Error> {
    let mut names = vec![OsString::from("\u{fffd}")];
    // macOS makes no directory with such a name.
    if cfg!(target_os = "linux") {
        names.push(OsString::from_vec(vec![0xff]));
    }
    for name in names {
        let directory = scratch_directory()?;
        let ambiguous = directory.path().join(&name);
        fs::create_dir(&ambiguous).map_err(test_io)?;
        let refused = ImageWorkspace::create_in(&ambiguous);
        let created = fs::read_dir(&ambiguous).map_err(test_io)?.count();
        if let Ok(workspace) = &refused {
            workspace.remove().map_err(test_io)?;
        }
        fs::remove_dir(&ambiguous).map_err(test_io)?;
        directory.close().map_err(test_io)?;

        let refused = refused.err().map(|error| error.kind());
        assert_eq!(refused, Some(io::ErrorKind::InvalidInput), "{name:?}");
        assert_eq!(created, 0);
    }
    Ok(())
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
    assert!(
        matches!(&discarded, Err(error) if error.kind() == io::ErrorKind::Other
            && error.to_string() == "the image has 0 of 1048576 bytes reserved"),
        "{discarded:?}"
    );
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
        "--uses",
        "TMPDIR",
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
            required_root: Some("TMPDIR"),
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
    for arguments in [
        &[][..],
        &["ext4", "--"],
        &["ext4", "cargo"],
        &["ext4", "--uses", "TMPDIR"],
        &["ext4", "--uses", "HOME", "--", "true"],
    ] {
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
        required_root: None,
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

fn marked_roots(mount_point: &Path) -> Result<(ScratchRoots, [HeldDirectory; 2]), Error> {
    let roots = ScratchRoots::on(Path::new(IMAGE), mount_point);
    let held = roots.open().map_err(test_io)?;
    held.iter()
        .try_for_each(HeldDirectory::mark_unused)
        .map_err(test_io)?;
    Ok((roots, held))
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

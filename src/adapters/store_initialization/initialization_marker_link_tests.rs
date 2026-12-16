//! Laws: marker-link verification refuses a demonstrated mismatch and reports
//! a failed observation as that failure, each without mutating the root.
//!
//! The `failed_open` laws provoke the failure with permission bits, which a
//! superuser is not subject to. They cannot run as root and fail there, with
//! a message that says so, instead of passing without having run.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::initialization_test_fixture::{TestResult, initialize, require_refusal, witness};
use super::{
    StoreInitializationBoundary as Boundary, StoreInitializationError as Error,
    StoreInitializationObserver, StoreInitializationPhase as Phase,
    StoreInitializationRefusal as Refusal,
};
use crate::adapters::filesystem_test_sandbox::TestDirectory;
use crate::adapters::{CanonicalStoreFormatMarker, FilesystemStoreAdmission};

/// Leaves `root` in the marker-linked state: `FORMAT` and `FORMAT.next` name
/// one canonical inode beside the complete namespace.
pub(super) fn link_marker(root: &Path) -> TestResult<()> {
    drop(initialize(root)?);
    Ok(fs::hard_link(
        root.join("FORMAT"),
        root.join("FORMAT.next"),
    )?)
}

/// Requires `prepare`d damage to the linked state to refuse as a link
/// mismatch and leave the root unchanged.
fn refuses_as_link_mismatch(
    name: &str,
    prepare: impl FnOnce(&Path) -> io::Result<()>,
) -> TestResult<()> {
    let sandbox = TestDirectory::create(name)?;
    link_marker(sandbox.path())?;
    prepare(sandbox.path())?;
    let before = witness(sandbox.path())?;

    require_refusal(initialize(sandbox.path()), &Refusal::MarkerLinkMismatch)?;

    assert_eq!(
        witness(sandbox.path())?,
        before,
        "{name}: the refusal mutated the root"
    );
    Ok(())
}

// Size: medium. Oracle: one inode whose bytes are read in full and differ from
// the canonical marker is a demonstrated mismatch, refused without mutation.
#[test]
fn one_marker_inode_with_noncanonical_bytes_is_a_link_mismatch() -> TestResult<()> {
    refuses_as_link_mismatch("initialization-marker-link-bytes", |root| {
        let mut damaged = CanonicalStoreFormatMarker::version_two().encoded().to_vec();
        if let Some(last) = damaged.last_mut() {
            *last ^= 0x01;
        }
        // `fs::write` truncates in place, so both names keep the one inode.
        fs::write(root.join("FORMAT"), &damaged)
    })
}

// Size: medium. Oracle: a symbolic link named `FORMAT` is observed without
// following it, so "the marker is not a regular file" is demonstrated. The
// link points at the canonical stage: following it would read the right bytes.
#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_marker_is_a_link_mismatch_not_an_io_failure() -> TestResult<()> {
    refuses_as_link_mismatch("initialization-marker-link-symlink", |root| {
        fs::remove_file(root.join("FORMAT"))?;
        std::os::unix::fs::symlink("FORMAT.next", root.join("FORMAT"))
    })
}

// Size: medium. Oracle: the rule holds for both names. A symbolic link named
// `FORMAT.next` beside a regular canonical `FORMAT` is observed without
// following it; the link points at that marker, so following it would verify.
#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_marker_stage_is_a_link_mismatch_not_an_io_failure() -> TestResult<()> {
    refuses_as_link_mismatch("initialization-marker-link-stage-symlink", |root| {
        fs::remove_file(root.join("FORMAT.next"))?;
        std::os::unix::fs::symlink("FORMAT", root.join("FORMAT.next"))
    })
}

// Size: medium. Oracle: a directory named `FORMAT` is a demonstrated
// non-regular entry. It takes the same kind observation as a symbolic link.
#[test]
fn a_directory_at_the_marker_is_a_link_mismatch() -> TestResult<()> {
    refuses_as_link_mismatch("initialization-marker-link-directory", |root| {
        fs::remove_file(root.join("FORMAT"))?;
        fs::create_dir(root.join("FORMAT"))
    })
}

/// Unix laws for a verification the filesystem fails after the marker was
/// observed to be a regular file.
#[cfg(unix)]
pub(super) mod failed_open {
    use std::os::unix::fs::PermissionsExt;

    use super::super::{StoreInitializationPrefix as Prefix, initialization_observation};
    use super::*;
    use crate::adapters::filesystem_directory::FilesystemDirectory;

    /// Replaces `FORMAT` with a regular file of the canonical bytes that no
    /// one may open: its kind is observable, its inode and bytes are not.
    pub(in super::super) fn make_marker_unreadable(root: &Path) -> io::Result<()> {
        let marker = root.join("FORMAT");
        fs::remove_file(&marker)?;
        fs::write(&marker, CanonicalStoreFormatMarker::version_two().encoded())?;
        fs::set_permissions(&marker, fs::Permissions::from_mode(0o000))
    }

    /// Fails unless this process is denied a file with no permission bits.
    ///
    /// A superuser is not denied, so no open failure can be provoked this
    /// way and the law cannot run. It fails rather than pass unrun.
    pub(in super::super) fn require_unprivileged_user(probe: &str) -> TestResult<()> {
        if permission_denial_is_enforced(probe)? {
            Ok(())
        } else {
            Err(
                "this law needs an unprivileged user: it provokes an open failure by \
                 removing a file's permission bits, which do not deny a superuser, so \
                 as root it cannot run. Run the suite as an unprivileged user."
                    .into(),
            )
        }
    }

    fn permission_denial_is_enforced(probe: &str) -> TestResult<bool> {
        let probe = TestDirectory::create(probe)?;
        let file = probe.path().join("probe");
        fs::write(&file, b"")?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000))?;
        match fs::File::open(&file) {
            Err(denied) if denied.kind() == io::ErrorKind::PermissionDenied => Ok(true),
            Err(other) => Err(other.into()),
            Ok(_) => Ok(false),
        }
    }

    /// Requires an observation failure whose source is the kernel's `EACCES`.
    pub(in super::super) fn require_denied_observation<T>(
        result: Result<T, Error>,
    ) -> TestResult<()> {
        match result {
            Err(Error::Io {
                phase: Phase::ObservePrefix,
                source,
            }) => {
                // Oracle: POSIX `open` of a file without read permission fails with `EACCES`.
                assert_eq!(
                    source.raw_os_error(),
                    Some(rustix::io::Errno::ACCESS.raw_os_error()),
                    "the original open failure must be the source: {source:?}"
                );
                Ok(())
            }
            Err(other) => {
                Err(format!("expected an ObservePrefix I/O failure, got {other:?}").into())
            }
            Ok(_) => Err("expected an ObservePrefix I/O failure, but the root was admitted".into()),
        }
    }

    // Size: medium. Oracle: an open the kernel denied demonstrates no
    // mismatch, so the failure is the phase's I/O failure with the kernel's error.
    #[test]
    fn a_failed_marker_open_during_link_verification_is_an_observation_failure_with_its_cause()
    -> TestResult<()> {
        require_unprivileged_user("initialization-marker-link-open-probe")?;
        let sandbox = TestDirectory::create("initialization-marker-link-open-failure")?;
        link_marker(sandbox.path())?;
        let before = witness(sandbox.path())?;
        make_marker_unreadable(sandbox.path())?;

        let failed = initialize(sandbox.path());

        require_denied_observation(failed)?;
        let marker = sandbox.path().join("FORMAT");
        assert_eq!(fs::metadata(&marker)?.permissions().mode() & 0o777, 0);
        fs::set_permissions(&marker, fs::Permissions::from_mode(0o644))?;
        assert_eq!(
            witness(sandbox.path())?,
            before,
            "the failed observation changed a name or a byte of the root"
        );
        Ok(())
    }

    // Size: medium. Oracle: the protocol runs the locked classification before
    // any resumed phase, so a failure there is followed by no phase and no effect.
    #[test]
    fn a_failed_link_verification_under_writer_authority_runs_no_later_phase() -> TestResult<()> {
        require_unprivileged_user("initialization-marker-link-locked-probe")?;
        let sandbox = TestDirectory::create("initialization-marker-link-locked-failure")?;
        link_marker(sandbox.path())?;
        let root = sandbox.path().to_path_buf();
        let record = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&record);
        // The first classification has passed when the lock phase returns; the
        // fault lands between it and the classification under writer authority.
        let observer: StoreInitializationObserver = Box::new(move |phase, boundary| {
            sink.lock()
                .map_err(|_| io::Error::other("boundary record poisoned"))?
                .push((phase, boundary));
            if phase == Phase::OpenAndLockWriterFile && boundary == Boundary::After {
                make_marker_unreadable(&root)?;
            }
            Ok(())
        });

        let failed = FilesystemStoreAdmission::initialize_observed_for_repository_tasks(
            sandbox.path(),
            observer,
        );

        require_denied_observation(failed)?;
        let boundaries = record
            .lock()
            .map_err(|_| "boundary record poisoned")?
            .clone();
        assert_eq!(
            boundaries,
            [
                (Phase::OpenAndLockWriterFile, Boundary::Before),
                (Phase::OpenAndLockWriterFile, Boundary::After),
            ],
            "a phase ran after the failed classification"
        );
        let marker = CanonicalStoreFormatMarker::version_two();
        assert_eq!(
            fs::read(sandbox.path().join("FORMAT.next"))?,
            marker.encoded(),
            "the stage must survive the failed classification"
        );
        let found = fs::symlink_metadata(sandbox.path().join("FORMAT"))?;
        assert!(
            found.is_file(),
            "the unreadable marker must be left as found"
        );
        assert_eq!(found.permissions().mode() & 0o777, 0);
        Ok(())
    }

    // Size: medium. Oracle: the classifier is the step that must report the
    // failure; a later re-verification reporting the same error is not it.
    #[test]
    fn the_classification_itself_returns_a_failed_marker_open() -> TestResult<()> {
        require_unprivileged_user("initialization-marker-link-classifier-probe")?;
        let sandbox = TestDirectory::create("initialization-marker-link-classifier")?;
        link_marker(sandbox.path())?;
        make_marker_unreadable(sandbox.path())?;
        let root =
            FilesystemDirectory::open_ambient_dir(sandbox.path(), cap_std::ambient_authority())?;

        let observed: Result<Prefix, Error> = initialization_observation::observe(&root);

        require_denied_observation(observed)
    }
}

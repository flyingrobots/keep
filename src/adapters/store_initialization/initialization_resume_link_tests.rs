//! Laws: resume from the marker-linked prefix classifies its re-verification of
//! the link by the same rule as observation, and runs no phase after a failure.
//!
//! The root changes after the locked classification returned `MarkerLinked`
//! and before resume re-verifies the link. No public entry point exposes that
//! window, so these laws enter resume directly with the classified prefix.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::initialization_execution::resume_classified;
use super::initialization_marker_link_tests::link_marker;
use super::initialization_test_fixture::{TestResult, witness};
use super::{
    StoreInitializationBoundary as Boundary, StoreInitializationError as Error,
    StoreInitializationPhase as Phase, StoreInitializationPrefix as Prefix,
    StoreInitializationRefusal as Refusal,
};
use crate::adapters::CanonicalStoreFormatMarker;
use crate::adapters::filesystem_directory::FilesystemDirectory;
use crate::adapters::filesystem_test_sandbox::TestDirectory;

type Boundaries = Vec<(Phase, Boundary)>;

/// What resume returned and every boundary it notified.
type Resumed = (Result<(), Error>, Boundaries);

/// Resumes `root` from `MarkerLinked`, recording every phase boundary.
fn resume_linked(root: &Path) -> TestResult<Resumed> {
    let directory = FilesystemDirectory::open_ambient_dir(root, cap_std::ambient_authority())?;
    let record: Arc<Mutex<Boundaries>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&record);
    let mut observer = move |phase, boundary| {
        sink.lock()
            .map_err(|_| io::Error::other("boundary record poisoned"))?
            .push((phase, boundary));
        Ok(())
    };
    let resumed = resume_classified(&directory, &mut observer, Prefix::MarkerLinked);
    let boundaries = record
        .lock()
        .map_err(|_| "boundary record poisoned")?
        .clone();
    Ok((resumed, boundaries))
}

/// Requires resume after `prepare`d damage to refuse as a link mismatch,
/// with no phase run and the root unchanged.
fn refuses_at_resume(name: &str, prepare: impl FnOnce(&Path) -> io::Result<()>) -> TestResult<()> {
    let sandbox = TestDirectory::create(name)?;
    link_marker(sandbox.path())?;
    prepare(sandbox.path())?;
    let before = witness(sandbox.path())?;

    let (resumed, boundaries) = resume_linked(sandbox.path())?;

    assert!(
        matches!(
            resumed,
            Err(Error::Refused {
                refusal: Refusal::MarkerLinkMismatch
            })
        ),
        "{name}: expected the MarkerLinkMismatch refusal, got {resumed:?}"
    );
    assert_eq!(boundaries, [], "{name}: a phase ran after the refusal");
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "{name}: the refusal mutated the root"
    );
    Ok(())
}

/// Rewrites the one inode both names share with `bytes`, keeping it shared.
fn rewrite_shared_inode(root: &Path, bytes: &[u8]) -> io::Result<()> {
    // `fs::write` truncates in place, so both names keep the one inode.
    fs::write(root.join("FORMAT.next"), bytes)
}

// Size: medium. Oracle: `FORMAT` replaced by a second inode with the canonical
// bytes is opened and found to be a different inode than `FORMAT.next`, a
// demonstrated mismatch; the protocol refuses it before any resumed phase.
#[test]
fn a_marker_that_disagrees_with_its_stage_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    refuses_at_resume("initialization-resume-link-mismatch", |root| {
        let marker = root.join("FORMAT");
        fs::remove_file(&marker)?;
        fs::write(&marker, CanonicalStoreFormatMarker::version_two().encoded())
    })
}

// Size: medium. Oracle: a symbolic link named `FORMAT.next` is observed
// without following it; it points at the canonical `FORMAT`, so following it
// would verify.
#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_stage_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    refuses_at_resume("initialization-resume-link-stage-symlink", |root| {
        fs::remove_file(root.join("FORMAT.next"))?;
        std::os::unix::fs::symlink("FORMAT", root.join("FORMAT.next"))
    })
}

// Size: medium. Oracle: a directory named `FORMAT.next` is a demonstrated
// non-regular entry.
#[test]
fn a_directory_at_the_stage_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    refuses_at_resume("initialization-resume-link-stage-directory", |root| {
        fs::remove_file(root.join("FORMAT.next"))?;
        fs::create_dir(root.join("FORMAT.next"))
    })
}

// Size: medium. Oracle: a shared inode one byte shorter than the canonical
// marker has a length that demonstrably differs.
#[test]
fn a_stage_of_the_wrong_length_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    refuses_at_resume("initialization-resume-link-stage-length", |root| {
        let canonical = CanonicalStoreFormatMarker::version_two();
        let encoded = canonical.encoded();
        let short = encoded
            .get(..encoded.len().saturating_sub(1))
            .ok_or_else(|| io::Error::other("empty canonical marker"))?;
        rewrite_shared_inode(root, short)
    })
}

// Size: medium. Oracle: one shared inode whose bytes are read in full and
// differ from the canonical marker in the last byte.
#[test]
fn a_shared_inode_with_noncanonical_bytes_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    refuses_at_resume("initialization-resume-link-stage-bytes", |root| {
        let mut damaged = CanonicalStoreFormatMarker::version_two().encoded().to_vec();
        if let Some(last) = damaged.last_mut() {
            *last ^= 0x01;
        }
        rewrite_shared_inode(root, &damaged)
    })
}

// Size: medium. Oracle: a name that vanished proves no disagreement; the
// failure is the observation's I/O failure with the kernel's `NotFound`.
#[test]
fn a_missing_stage_at_resume_is_an_io_failure_with_its_cause() -> TestResult<()> {
    let sandbox = TestDirectory::create("initialization-resume-link-stage-missing")?;
    link_marker(sandbox.path())?;
    fs::remove_file(sandbox.path().join("FORMAT.next"))?;
    let before = witness(sandbox.path())?;

    let (resumed, boundaries) = resume_linked(sandbox.path())?;

    match &resumed {
        Err(Error::Io {
            phase: Phase::ObservePrefix,
            source,
        }) => assert_eq!(source.kind(), io::ErrorKind::NotFound, "{source:?}"),
        other => return Err(format!("expected an ObservePrefix NotFound, got {other:?}").into()),
    }
    assert_eq!(boundaries, [], "a phase ran after the failed verification");
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "the failure mutated the root"
    );
    Ok(())
}

/// Unix laws for a re-verification the filesystem fails during resume.
#[cfg(unix)]
mod failed_open {
    use std::os::unix::fs::PermissionsExt;

    use super::super::initialization_marker_link_tests::failed_open::{
        make_marker_unreadable, require_denied_observation, require_unprivileged_user,
    };
    use super::*;

    /// Requires resume to fail with `EACCES` after `prepare` makes `name`
    /// unreadable, with no phase run and the root unchanged once readable.
    fn denied_at_resume(
        sandbox: &str,
        name: &str,
        prepare: impl FnOnce(&Path) -> io::Result<()>,
    ) -> TestResult<()> {
        require_unprivileged_user(&format!("{sandbox}-probe"))?;
        let sandbox = TestDirectory::create(sandbox)?;
        link_marker(sandbox.path())?;
        let before = witness(sandbox.path())?;
        prepare(sandbox.path())?;

        let (resumed, boundaries) = resume_linked(sandbox.path())?;

        require_denied_observation(resumed)?;
        assert_eq!(boundaries, [], "a phase ran after the failed verification");
        let entry = sandbox.path().join(name);
        assert_eq!(fs::metadata(&entry)?.permissions().mode() & 0o777, 0);
        fs::set_permissions(&entry, fs::Permissions::from_mode(0o644))?;
        assert_eq!(
            witness(sandbox.path())?,
            before,
            "the failed verification changed a name or a byte of the root"
        );
        Ok(())
    }

    // Size: medium. Oracle: an open of `FORMAT` the kernel denied demonstrates
    // no mismatch, so resume reports `ObservePrefix` with the kernel's `EACCES`
    // and runs no phase after it.
    #[test]
    fn a_failed_marker_open_at_resume_is_an_io_failure_with_its_cause() -> TestResult<()> {
        denied_at_resume(
            "initialization-resume-link-open-failure",
            "FORMAT",
            make_marker_unreadable,
        )
    }

    // Size: medium. Oracle: the same for `FORMAT.next`, opened first by resume.
    #[test]
    fn a_failed_stage_open_at_resume_is_an_io_failure_with_its_cause() -> TestResult<()> {
        denied_at_resume(
            "initialization-resume-link-stage-open-failure",
            "FORMAT.next",
            |root| fs::set_permissions(root.join("FORMAT.next"), fs::Permissions::from_mode(0o000)),
        )
    }
}

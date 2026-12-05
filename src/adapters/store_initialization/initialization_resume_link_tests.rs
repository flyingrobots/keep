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

// Size: medium. Oracle: `FORMAT` replaced by a second inode with the canonical
// bytes is opened and found to be a different inode than `FORMAT.next`, a
// demonstrated mismatch; the protocol refuses it before any resumed phase.
#[test]
fn a_marker_that_disagrees_with_its_stage_at_resume_is_a_link_mismatch_refusal() -> TestResult<()> {
    let sandbox = TestDirectory::create("initialization-resume-link-mismatch")?;
    link_marker(sandbox.path())?;
    let marker = sandbox.path().join("FORMAT");
    fs::remove_file(&marker)?;
    fs::write(&marker, CanonicalStoreFormatMarker::version_two().encoded())?;
    let before = witness(sandbox.path())?;

    let (resumed, boundaries) = resume_linked(sandbox.path())?;

    assert!(
        matches!(
            resumed,
            Err(Error::Refused {
                refusal: Refusal::MarkerLinkMismatch
            })
        ),
        "expected the MarkerLinkMismatch refusal, got {resumed:?}"
    );
    assert_eq!(boundaries, [], "a phase ran after the refusal");
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "the refusal mutated the root"
    );
    Ok(())
}

/// Unix law for a re-verification the filesystem fails during resume.
#[cfg(unix)]
mod failed_open {
    use std::os::unix::fs::PermissionsExt;

    use super::super::initialization_marker_link_tests::failed_open::{
        make_marker_unreadable, require_denied_observation, require_unprivileged_user,
    };
    use super::*;

    // Size: medium. Oracle: an open of `FORMAT` the kernel denied demonstrates
    // no mismatch, so resume reports `ObservePrefix` with the kernel's `EACCES`
    // and runs no phase after it.
    #[test]
    fn a_failed_marker_open_at_resume_is_an_io_failure_with_its_cause() -> TestResult<()> {
        require_unprivileged_user("initialization-resume-link-open-probe")?;
        let sandbox = TestDirectory::create("initialization-resume-link-open-failure")?;
        link_marker(sandbox.path())?;
        make_marker_unreadable(sandbox.path())?;

        let (resumed, boundaries) = resume_linked(sandbox.path())?;

        require_denied_observation(resumed)?;
        assert_eq!(boundaries, [], "a phase ran after the failed verification");
        let marker = sandbox.path().join("FORMAT");
        assert_eq!(fs::metadata(&marker)?.permissions().mode() & 0o777, 0);
        Ok(())
    }
}

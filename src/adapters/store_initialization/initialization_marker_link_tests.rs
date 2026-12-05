//! Laws: marker-link verification refuses a demonstrated mismatch and reports
//! a failed observation as that failure, each without mutating the root.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::initialization_test_fixture::{TestResult, initialize, require_refusal, witness};
use super::{
    StoreInitialization, StoreInitializationBoundary as Boundary,
    StoreInitializationError as Error, StoreInitializationObserver,
    StoreInitializationPhase as Phase, StoreInitializationRefusal as Refusal,
};
use crate::adapters::filesystem_test_sandbox::TestDirectory;
use crate::adapters::{CanonicalStoreFormatMarker, FilesystemStoreAdmission};

/// Leaves `root` in the marker-linked state: `FORMAT` and `FORMAT.next` name
/// one canonical inode beside the complete namespace.
fn link_marker(root: &Path) -> TestResult<()> {
    drop(initialize(root)?);
    Ok(fs::hard_link(
        root.join("FORMAT"),
        root.join("FORMAT.next"),
    )?)
}

/// Replaces `FORMAT` with a link to the canonical stage.
///
/// Every marker open follows no links, so the kernel refuses this open with
/// `ELOOP` whatever the user: a deterministic open failure that proves
/// nothing about the marker's bytes or inode.
#[cfg(unix)]
fn make_marker_unopenable(root: &Path) -> io::Result<()> {
    fs::remove_file(root.join("FORMAT"))?;
    std::os::unix::fs::symlink("FORMAT.next", root.join("FORMAT"))
}

/// Requires an observation failure whose source is the kernel's own `ELOOP`.
#[cfg(unix)]
fn require_observation_loop(result: Result<StoreInitialization, Error>) -> TestResult<()> {
    match result {
        Err(Error::Io {
            phase: Phase::ObservePrefix,
            source,
        }) => {
            // Oracle: POSIX `open` with `O_NOFOLLOW` on a symbolic link fails with `ELOOP`.
            assert_eq!(
                source.raw_os_error(),
                Some(rustix::io::Errno::LOOP.raw_os_error()),
                "the original open failure must be the source: {source:?}"
            );
            Ok(())
        }
        Err(other) => Err(format!("expected an ObservePrefix I/O failure, got {other:?}").into()),
        Ok(_) => Err("expected an ObservePrefix I/O failure, but initialization admitted".into()),
    }
}

// Size: medium. Oracle: an open the kernel refused demonstrates no mismatch,
// so the failure is the phase's I/O failure and carries the kernel's error.
#[cfg(unix)]
#[test]
fn a_failed_marker_open_during_link_verification_is_an_observation_failure_with_its_cause()
-> TestResult<()> {
    let sandbox = TestDirectory::create("initialization-marker-link-open-failure")?;
    link_marker(sandbox.path())?;
    make_marker_unopenable(sandbox.path())?;
    let before = witness(sandbox.path())?;

    let failed = initialize(sandbox.path());

    require_observation_loop(failed)?;
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "the failed observation mutated the root"
    );
    Ok(())
}

// Size: medium. Oracle: the protocol runs the locked classification before
// any resumed phase, so a failure there is followed by no phase and no effect.
#[cfg(unix)]
#[test]
fn a_failed_link_verification_under_writer_authority_runs_no_later_phase() -> TestResult<()> {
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
            make_marker_unopenable(&root)?;
        }
        Ok(())
    });

    let failed = FilesystemStoreAdmission::initialize_observed_for_repository_tasks(
        sandbox.path(),
        observer,
    );

    require_observation_loop(failed)?;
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
    assert!(
        fs::symlink_metadata(sandbox.path().join("FORMAT"))?.is_symlink(),
        "the unopenable marker must be left as found"
    );
    Ok(())
}

// Size: medium. Oracle: one inode whose bytes are read in full and differ from
// the canonical marker is a demonstrated mismatch, refused without mutation.
#[test]
fn one_marker_inode_with_noncanonical_bytes_is_a_link_mismatch() -> TestResult<()> {
    let sandbox = TestDirectory::create("initialization-marker-link-bytes")?;
    link_marker(sandbox.path())?;
    let mut damaged = CanonicalStoreFormatMarker::version_two().encoded().to_vec();
    let last = damaged.last_mut().ok_or("the canonical marker is empty")?;
    *last ^= 0x01;
    // `fs::write` truncates in place, so both names keep the one inode.
    fs::write(sandbox.path().join("FORMAT"), &damaged)?;
    let before = witness(sandbox.path())?;

    require_refusal(initialize(sandbox.path()), &Refusal::MarkerLinkMismatch)?;

    assert_eq!(
        witness(sandbox.path())?,
        before,
        "the refusal mutated the root"
    );
    Ok(())
}

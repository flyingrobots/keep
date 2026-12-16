//! Laws: resume from a prefix that staged `FORMAT.next` without linking it
//! classifies its reopen of the stage by the same rule as observation, and
//! runs no phase after a failure.
//!
//! The prefixes are `MarkerStaged`, `ReaderFenced` and `Directories`. The
//! root changes after the locked classification returned the prefix and before
//! resume reopens the stage. No public entry point exposes that window, so
//! these laws enter resume directly with the classified prefix.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::initialization_execution::resume_classified;
use super::initialization_test_fixture::{TestResult, witness};
use super::{
    StoreInitializationBoundary as Boundary, StoreInitializationDirectory as Directory,
    StoreInitializationError as Error, StoreInitializationPhase as Phase,
    StoreInitializationPrefix as Prefix, StoreInitializationRefusal as Refusal,
};
use crate::adapters::filesystem_directory::FilesystemDirectory;
use crate::adapters::filesystem_namespace_refusal::FilesystemEntryKind;
use crate::adapters::filesystem_test_sandbox::TestDirectory;
use crate::adapters::{CanonicalStoreFormatMarker, FORMAT_MARKER_LENGTH};

type Boundaries = Vec<(Phase, Boundary)>;

const MARKER_STAGED: Prefix = Prefix::MarkerStaged;
const READER_FENCED: Prefix = Prefix::ReaderFenced;
const DIRECTORIES: Prefix = Prefix::Directories {
    last: Directory::Staging,
};

/// Leaves `root` in `prefix` with a complete canonical `FORMAT.next`.
fn stage(root: &Path, prefix: Prefix) -> TestResult<()> {
    fs::write(root.join("writer.lock"), b"")?;
    fs::write(
        root.join("FORMAT.next"),
        CanonicalStoreFormatMarker::version_two().encoded(),
    )?;
    if prefix != MARKER_STAGED {
        fs::write(root.join("reader.lock"), b"")?;
    }
    if prefix == DIRECTORIES {
        fs::create_dir(root.join(Directory::Staging.path()))?;
    }
    Ok(())
}

/// Resumes `root` from `prefix`, returning the result and every boundary notified.
fn resume(root: &Path, prefix: Prefix) -> TestResult<(Result<(), Error>, Boundaries)> {
    let directory = FilesystemDirectory::open_ambient_dir(root, cap_std::ambient_authority())?;
    let record: Arc<Mutex<Boundaries>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&record);
    let mut observer = move |phase, boundary| {
        sink.lock()
            .map_err(|_| io::Error::other("boundary record poisoned"))?
            .push((phase, boundary));
        Ok(())
    };
    let resumed = resume_classified(&directory, &mut observer, prefix);
    let boundaries = record
        .lock()
        .map_err(|_| "boundary record poisoned")?
        .clone();
    Ok((resumed, boundaries))
}

/// Requires resume from `prefix` after `damage` to refuse with exactly
/// `expected`, with no phase run and the root unchanged.
fn refuses_at_resume(
    name: &str,
    prefix: Prefix,
    damage: impl FnOnce(&Path) -> io::Result<()>,
    expected: &Refusal,
) -> TestResult<()> {
    let sandbox = TestDirectory::create(name)?;
    stage(sandbox.path(), prefix)?;
    damage(sandbox.path())?;
    let before = witness(sandbox.path())?;

    let (resumed, boundaries) = resume(sandbox.path(), prefix)?;

    match &resumed {
        Err(Error::Refused { refusal }) if refusal == expected => {}
        other => return Err(format!("{name}: expected {expected:?}, got {other:?}").into()),
    }
    assert_eq!(boundaries, [], "{name}: a phase ran after the refusal");
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "{name}: the refusal mutated the root"
    );
    Ok(())
}

/// Requires resume from `prefix` with `FORMAT.next` removed to fail as the
/// observation's I/O failure with `NotFound`, with no phase run.
fn missing_stage_fails_at_resume(name: &str, prefix: Prefix) -> TestResult<()> {
    let sandbox = TestDirectory::create(name)?;
    stage(sandbox.path(), prefix)?;
    fs::remove_file(sandbox.path().join("FORMAT.next"))?;
    let before = witness(sandbox.path())?;

    let (resumed, boundaries) = resume(sandbox.path(), prefix)?;

    match &resumed {
        Err(Error::Io {
            phase: Phase::ObservePrefix,
            source,
        }) => assert_eq!(source.kind(), io::ErrorKind::NotFound, "{name}: {source:?}"),
        other => {
            return Err(format!("{name}: expected ObservePrefix NotFound, got {other:?}").into());
        }
    }
    assert_eq!(boundaries, [], "{name}: a phase ran after the failure");
    assert_eq!(
        witness(sandbox.path())?,
        before,
        "{name}: the failure mutated the root"
    );
    Ok(())
}

/// Flips the last byte of `FORMAT.next`, keeping its canonical length.
fn flip_last_byte(root: &Path) -> io::Result<()> {
    let mut damaged = CanonicalStoreFormatMarker::version_two().encoded().to_vec();
    if let Some(last) = damaged.last_mut() {
        *last ^= 0x01;
    }
    fs::write(root.join("FORMAT.next"), damaged)
}

/// The refusal observation gives a stage of `observed_length` noncanonical bytes.
fn stage_mismatch(observed_length: usize) -> TestResult<Refusal> {
    Ok(Refusal::MarkerStageMismatch {
        expected_length: FORMAT_MARKER_LENGTH,
        observed_length: u64::try_from(observed_length)?,
    })
}

// Size: medium. Oracle: the stage's bytes are read in full and differ from the
// canonical marker in the last byte; observation names that MarkerStageMismatch.
#[test]
fn a_noncanonical_stage_at_resume_from_marker_staged_is_a_stage_mismatch_refusal() -> TestResult<()>
{
    let expected = stage_mismatch(FORMAT_MARKER_LENGTH)?;
    refuses_at_resume(
        "init-resume-stage-bytes-staged",
        MARKER_STAGED,
        flip_last_byte,
        &expected,
    )
}

// Size: medium. Oracle: as above, from the reader-fenced prefix.
#[test]
fn a_noncanonical_stage_at_resume_from_reader_fenced_is_a_stage_mismatch_refusal() -> TestResult<()>
{
    let expected = stage_mismatch(FORMAT_MARKER_LENGTH)?;
    refuses_at_resume(
        "init-resume-stage-bytes-fenced",
        READER_FENCED,
        flip_last_byte,
        &expected,
    )
}

// Size: medium. Oracle: as above, from a directories prefix.
#[test]
fn a_noncanonical_stage_at_resume_from_directories_is_a_stage_mismatch_refusal() -> TestResult<()> {
    let expected = stage_mismatch(FORMAT_MARKER_LENGTH)?;
    refuses_at_resume(
        "init-resume-stage-bytes-dirs",
        DIRECTORIES,
        flip_last_byte,
        &expected,
    )
}

// Size: medium. Oracle: a canonical byte prefix one byte short is not the
// complete stage these prefixes require; its length demonstrably differs.
#[test]
fn a_short_stage_at_resume_from_marker_staged_is_a_stage_mismatch_refusal() -> TestResult<()> {
    let short = FORMAT_MARKER_LENGTH.checked_sub(1).ok_or("empty marker")?;
    let expected = stage_mismatch(short)?;
    refuses_at_resume(
        "init-resume-stage-short",
        MARKER_STAGED,
        |root| {
            let canonical = CanonicalStoreFormatMarker::version_two();
            let bytes = canonical
                .encoded()
                .get(..short)
                .ok_or_else(|| io::Error::other("marker shorter than its length"))?;
            fs::write(root.join("FORMAT.next"), bytes)
        },
        &expected,
    )
}

// Size: medium. Oracle: a directory named `FORMAT.next` is observed without
// following it; observation names that kind WrongKind.
#[test]
fn a_directory_at_the_stage_at_resume_is_a_wrong_kind_refusal() -> TestResult<()> {
    refuses_at_resume(
        "init-resume-stage-directory",
        MARKER_STAGED,
        |root| {
            fs::remove_file(root.join("FORMAT.next"))?;
            fs::create_dir(root.join("FORMAT.next"))
        },
        &Refusal::WrongKind {
            entry: "FORMAT.next",
            expected: FilesystemEntryKind::File,
            observed: FilesystemEntryKind::Directory,
        },
    )
}

// Size: medium. Oracle: a symbolic link to a canonical file would verify if
// followed; observed without following, it is the wrong kind.
#[cfg(unix)]
#[test]
fn a_symbolic_link_at_the_stage_at_resume_is_a_wrong_kind_refusal() -> TestResult<()> {
    refuses_at_resume(
        "init-resume-stage-symlink",
        MARKER_STAGED,
        |root| {
            fs::rename(root.join("FORMAT.next"), root.join("staging"))?;
            std::os::unix::fs::symlink("staging", root.join("FORMAT.next"))
        },
        &Refusal::WrongKind {
            entry: "FORMAT.next",
            expected: FilesystemEntryKind::File,
            observed: FilesystemEntryKind::Symlink,
        },
    )
}

// Size: medium. Oracle: a name that vanished proves no disagreement; the
// failure is the observation's I/O failure with the kernel's `NotFound`.
#[test]
fn a_missing_stage_at_resume_from_marker_staged_is_an_io_failure_with_its_cause() -> TestResult<()>
{
    missing_stage_fails_at_resume("init-resume-stage-missing-staged", MARKER_STAGED)
}

// Size: medium. Oracle: as above, from the reader-fenced prefix.
#[test]
fn a_missing_stage_at_resume_from_reader_fenced_is_an_io_failure_with_its_cause() -> TestResult<()>
{
    missing_stage_fails_at_resume("init-resume-stage-missing-fenced", READER_FENCED)
}

// Size: medium. Oracle: as above, from a directories prefix.
#[test]
fn a_missing_stage_at_resume_from_directories_is_an_io_failure_with_its_cause() -> TestResult<()> {
    missing_stage_fails_at_resume("init-resume-stage-missing-dirs", DIRECTORIES)
}

/// Unix law for a reopen the filesystem fails during resume.
#[cfg(unix)]
mod failed_open {
    use std::os::unix::fs::PermissionsExt;

    use super::super::initialization_marker_link_tests::failed_open::{
        require_denied_observation, require_unprivileged_user,
    };
    use super::*;

    // Size: medium. Oracle: an open of `FORMAT.next` the kernel denied
    // demonstrates no mismatch, so resume reports `ObservePrefix` with the
    // kernel's `EACCES` and runs no phase after it.
    #[test]
    fn a_failed_stage_open_at_resume_from_marker_staged_is_an_io_failure_with_its_cause()
    -> TestResult<()> {
        require_unprivileged_user("init-resume-stage-denied-probe")?;
        let sandbox = TestDirectory::create("init-resume-stage-denied")?;
        stage(sandbox.path(), MARKER_STAGED)?;
        let before = witness(sandbox.path())?;
        let entry = sandbox.path().join("FORMAT.next");
        fs::set_permissions(&entry, fs::Permissions::from_mode(0o000))?;

        let (resumed, boundaries) = resume(sandbox.path(), MARKER_STAGED)?;

        require_denied_observation(resumed)?;
        assert_eq!(boundaries, [], "a phase ran after the failed reopen");
        fs::set_permissions(&entry, fs::Permissions::from_mode(0o644))?;
        assert_eq!(
            witness(sandbox.path())?,
            before,
            "the failed reopen mutated the root"
        );
        Ok(())
    }
}

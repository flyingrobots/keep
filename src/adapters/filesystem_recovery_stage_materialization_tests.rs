//! These laws own exact recovery-stage materialization: admitted bytes, a
//! short stage, and trailing bytes. Size: small to medium (owned filesystem).
//! Oracle: the stated fixture bytes and lengths.

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use crate::adapters::filesystem_directory::FilesystemDirectory as Dir;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::ambient_authority;
use cap_std::fs::OpenOptions;

use super::*;
use crate::adapters::FilesystemOperationRefusal as Refusal;
use crate::adapters::filesystem_test_sandbox::TestDirectory;

#[test]
fn read_exact_reads_expected_bytes_without_trailing() -> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("stage-materialization-exact")?;
    let path = sandbox.path().join("stage.bin");
    fs::write(&path, b"abcdef")?;
    let mut file = open_for_tests(&path)?;
    let encoded = super::read_and_position(
        &mut file,
        RecoveryStage::Segment,
        RecoveryStageLength::from_validated(6),
    )?;
    assert_eq!(encoded.as_ref(), b"abcdef");
    drop(file);
    sandbox.remove()?;
    Ok(())
}

#[test]
fn read_and_position_rejects_short_stage() -> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("stage-materialization-short")?;
    let path = sandbox.path().join("stage.bin");
    fs::write(&path, b"abc")?;
    let mut file = open_for_tests(&path)?;
    let Err(error) = super::read_and_position(
        &mut file,
        RecoveryStage::Segment,
        RecoveryStageLength::from_validated(5),
    ) else {
        return Err(Box::new(io::Error::new(
            io::ErrorKind::InvalidData,
            "short stage materialization should have failed",
        )));
    };

    assert!(matches!(
        error,
        FilesystemRecoveryStageError::Materialize {
            stage: RecoveryStage::Segment,
            expected,
            source,
        } if expected.get() == 5 && source.kind() == std::io::ErrorKind::UnexpectedEof
    ));
    drop(file);
    sandbox.remove()?;
    Ok(())
}

#[test]
fn a_stage_shorter_than_admitted_refuses_with_both_lengths() -> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("stage-materialization-truncated")?;
    let path = sandbox.path().join("stage.bin");
    fs::write(&path, b"abc")?;
    let mut file = open_for_tests(&path)?;
    let refused = super::read_and_position(
        &mut file,
        RecoveryStage::Segment,
        RecoveryStageLength::from_validated(5),
    );
    let Err(FilesystemRecoveryStageError::Materialize { source, .. }) = refused else {
        return Err("a truncated stage did not refuse at materialization".into());
    };

    assert_eq!(
        (
            source.kind(),
            source
                .get_ref()
                .and_then(|payload| payload.downcast_ref::<Refusal>())
                .copied()
        ),
        (
            io::ErrorKind::UnexpectedEof,
            Some(Refusal::RecoveryStageTruncated {
                expected: 5,
                observed: 3
            })
        )
    );
    drop(file);
    sandbox.remove()?;
    Ok(())
}

#[test]
fn read_and_position_rejects_trailing_bytes() -> Result<(), Box<dyn Error>> {
    let sandbox = TestDirectory::create("stage-materialization-trailing")?;
    let path = sandbox.path().join("stage.bin");
    fs::write(&path, b"abcdef")?;
    let mut file = open_for_tests(&path)?;
    let Err(error) = super::read_and_position(
        &mut file,
        RecoveryStage::Segment,
        RecoveryStageLength::from_validated(3),
    ) else {
        return Err(Box::new(io::Error::new(
            io::ErrorKind::InvalidData,
            "trailing stage materialization should have failed",
        )));
    };

    assert!(matches!(
        error,
        FilesystemRecoveryStageError::LengthChanged {
            stage: RecoveryStage::Segment,
            expected,
            observed: 6,
        } if expected.get() == 3
    ));
    drop(file);
    sandbox.remove()?;
    Ok(())
}

fn open_for_tests(path: &Path) -> Result<File, Box<dyn Error>> {
    let directory_path = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "stage fixture path does not have a parent directory",
        )
    })?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "stage fixture path has no UTF-8 file name",
            )
        })?;
    let directory = Dir::open_ambient_dir(directory_path, ambient_authority())?;
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No).nonblock(true);
    let file = directory.open_with(file_name, &options)?;
    Ok(file)
}

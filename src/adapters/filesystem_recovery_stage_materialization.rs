//! This module owns exact writable recovery-stage materialization.

use std::io::{self, Read, Seek, SeekFrom};

use cap_std::fs::File;

use super::{
    FilesystemOperationRefusal, FilesystemRecoveryStageError, RecoveryStage, RecoveryStageLength,
};

pub(super) fn read_and_position(
    file: &mut File,
    stage: RecoveryStage,
    length: RecoveryStageLength,
) -> Result<Box<[u8]>, FilesystemRecoveryStageError> {
    let mut encoded = allocate(stage, length)?;
    file.seek(SeekFrom::Start(0))
        .map_err(|source| FilesystemRecoveryStageError::Position { stage, source })?;
    read_exact(file, stage, length, &mut encoded)?;
    verify_position(file, stage, length)?;
    Ok(encoded.into_boxed_slice())
}

fn allocate(
    stage: RecoveryStage,
    length: RecoveryStageLength,
) -> Result<Vec<u8>, FilesystemRecoveryStageError> {
    let host_length = usize::try_from(length.get()).map_err(|_source| {
        FilesystemRecoveryStageError::MaterializeAddressSpace {
            stage,
            byte_count: length.get(),
        }
    })?;
    let mut encoded = Vec::new();
    encoded.try_reserve_exact(host_length).map_err(|source| {
        FilesystemRecoveryStageError::MaterializeAllocation {
            stage,
            byte_count: length.get(),
            source,
        }
    })?;
    Ok(encoded)
}

fn read_exact(
    file: &mut File,
    stage: RecoveryStage,
    length: RecoveryStageLength,
    encoded: &mut Vec<u8>,
) -> Result<(), FilesystemRecoveryStageError> {
    let expected = length.get();
    let observed = file
        .by_ref()
        .take(expected)
        .read_to_end(encoded)
        .map_err(|source| FilesystemRecoveryStageError::Materialize {
            stage,
            expected: length,
            source,
        })?;
    let observed = match u64::try_from(observed) {
        Ok(observed) => observed,
        Err(_source) => {
            return Err(FilesystemRecoveryStageError::LengthChanged {
                stage,
                expected: length,
                observed: observed_length(file, stage, length)?,
            });
        }
    };
    if observed < expected {
        return Err(FilesystemRecoveryStageError::Materialize {
            stage,
            expected: length,
            source: io::Error::new(
                io::ErrorKind::UnexpectedEof,
                FilesystemOperationRefusal::RecoveryStageTruncated { expected, observed },
            ),
        });
    }
    reject_trailing_bytes(file, stage, length)?;
    Ok(())
}

fn reject_trailing_bytes(
    file: &mut File,
    stage: RecoveryStage,
    expected: RecoveryStageLength,
) -> Result<(), FilesystemRecoveryStageError> {
    let mut trailing = [0_u8; 1];
    loop {
        match file.read(&mut trailing) {
            Ok(0) => return Ok(()),
            Ok(_trailing_bytes) => {
                return Err(FilesystemRecoveryStageError::LengthChanged {
                    stage,
                    expected,
                    observed: observed_length(file, stage, expected)?,
                });
            }
            Err(source) if source.kind() == io::ErrorKind::Interrupted => {}
            Err(source) => {
                return Err(FilesystemRecoveryStageError::Materialize {
                    stage,
                    expected,
                    source,
                });
            }
        }
    }
}

/// Reports the stage's actual length when its bytes disagree with `expected`.
///
/// `LengthChanged.observed` names what the filesystem holds now, not a guess
/// derived from the read that detected the disagreement.
fn observed_length(
    file: &File,
    stage: RecoveryStage,
    expected: RecoveryStageLength,
) -> Result<u64, FilesystemRecoveryStageError> {
    file.metadata()
        .map(|metadata| metadata.len())
        .map_err(|source| FilesystemRecoveryStageError::Materialize {
            stage,
            expected,
            source,
        })
}

pub(super) fn verify_position(
    file: &mut File,
    stage: RecoveryStage,
    expected: RecoveryStageLength,
) -> Result<(), FilesystemRecoveryStageError> {
    let observed = file
        .stream_position()
        .map_err(|source| FilesystemRecoveryStageError::Position { stage, source })?;
    if observed == expected.get() {
        Ok(())
    } else {
        Err(FilesystemRecoveryStageError::PositionMismatch {
            stage,
            expected,
            observed,
        })
    }
}

#[cfg(test)]
#[path = "filesystem_recovery_stage_materialization_tests.rs"]
mod tests;

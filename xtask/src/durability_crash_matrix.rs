//! This module owns deterministic subprocess durability crash-matrix execution.

mod child;
mod child_diagnostic;
mod child_exit;
mod error;
mod evidence;
mod process;
mod production_protocol;
mod readiness;
mod restart;

use std::ffi::{OsStr, OsString};
use std::path::Path;

pub(crate) use error::DurabilityCrashMatrixError;
use xtask::{
    DurabilityCrashCase, DurabilityCrashOccurrence, DurabilityCrashPoint, DurabilityCrashPosition,
    DurabilityCrashSequence,
};

const CASE_ARGUMENT: &str = "--case";
const SEQUENCE_ARGUMENT: &str = "--sequence";

pub(crate) fn run(
    repository_root: &Path,
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<(), DurabilityCrashMatrixError> {
    let Some(flag) = arguments.next() else {
        for case in DurabilityCrashCase::all() {
            run_case(repository_root, case)?;
        }
        return Ok(());
    };
    if flag == OsStr::new(SEQUENCE_ARGUMENT) {
        let sequence = parse_sequence(&mut arguments)?;
        if let Some(option) = arguments.next() {
            if sequence != DurabilityCrashSequence::Retention
                || (option != "--export"
                    && option != "--freeze-plan"
                    && option != "--collect"
                    && option != "--collect-failure")
            {
                return Err(DurabilityCrashMatrixError::Usage);
            }
            let output = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
            refuse_extra(&mut arguments)?;
            if option == "--collect-failure" {
                return evidence::failure(Path::new(&output));
            }
            if option == "--collect" {
                return evidence::collect(Path::new(&output));
            }
            if option == "--freeze-plan" {
                return evidence::freeze(Path::new(&output));
            }
            return evidence::export(repository_root, Path::new(&output));
        }
        for case in DurabilityCrashCase::in_sequence(sequence) {
            run_case(repository_root, case)?;
        }
        return Ok(());
    }
    if flag != OsStr::new(CASE_ARGUMENT) {
        return Err(DurabilityCrashMatrixError::Usage);
    }
    let case = parse_case(&mut arguments)?;
    refuse_extra(&mut arguments)?;
    run_case(repository_root, case)
}

pub(crate) fn run_child(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<(), DurabilityCrashMatrixError> {
    let case = parse_case(&mut arguments)?;
    let case_root = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
    let readiness_socket = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
    refuse_extra(&mut arguments)?;
    child::run(case, Path::new(&case_root), Path::new(&readiness_socket))
}

/// Parses `POINT POSITION [OCCURRENCE]`; the occurrence is read only for an
/// occurrence-counted boundary and defaults to the first occurrence.
fn parse_case(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<DurabilityCrashCase, DurabilityCrashMatrixError> {
    let point_argument = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
    let point_text = point_argument
        .to_str()
        .ok_or(DurabilityCrashMatrixError::InvalidPointEncoding)?;
    let point = DurabilityCrashPoint::from_identifier(point_text)
        .ok_or_else(|| DurabilityCrashMatrixError::UnknownPoint(point_text.into()))?;
    let position_argument = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
    let position_text = position_argument
        .to_str()
        .ok_or(DurabilityCrashMatrixError::InvalidPositionEncoding)?;
    let position = DurabilityCrashPosition::from_identifier(position_text)
        .ok_or_else(|| DurabilityCrashMatrixError::UnknownPosition(position_text.into()))?;
    let occurrence = if point.occurrence_counted() {
        Some(parse_occurrence(arguments)?)
    } else {
        None
    };
    DurabilityCrashCase::new(point, position, occurrence)
        .map_err(DurabilityCrashMatrixError::InvalidCase)
}

fn parse_occurrence(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<DurabilityCrashOccurrence, DurabilityCrashMatrixError> {
    let Some(argument) = arguments.next() else {
        return Ok(DurabilityCrashOccurrence::FIRST);
    };
    let text = argument
        .to_str()
        .ok_or(DurabilityCrashMatrixError::InvalidOccurrenceEncoding)?;
    text.parse()
        .map(DurabilityCrashOccurrence::new)
        .map_err(|_| DurabilityCrashMatrixError::UnknownOccurrence(text.into()))
}

fn parse_sequence(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<DurabilityCrashSequence, DurabilityCrashMatrixError> {
    let argument = arguments.next().ok_or(DurabilityCrashMatrixError::Usage)?;
    let text = argument
        .to_str()
        .ok_or(DurabilityCrashMatrixError::InvalidSequenceEncoding)?;
    DurabilityCrashSequence::from_identifier(text)
        .ok_or_else(|| DurabilityCrashMatrixError::UnknownSequence(text.into()))
}

fn refuse_extra(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<(), DurabilityCrashMatrixError> {
    if arguments.next().is_some() {
        Err(DurabilityCrashMatrixError::Usage)
    } else {
        Ok(())
    }
}

fn run_case(
    repository_root: &Path,
    case: DurabilityCrashCase,
) -> Result<(), DurabilityCrashMatrixError> {
    process::run(repository_root, case).map_err(|source| source.at_case(case))
}

#[cfg(test)]
mod export_tests;

//! This module owns parsing one tab-separated ledger row into a typed
//! [`MutationRow`], including the closed column vocabularies.

use crate::mutation_ledger::{
    BaseFixture, ChecksumPosture, LedgerError, MutationRow, Operation, Record, Stage, record_end,
};
use crate::support::decode_hex;

/// Parses and admits one data row at 1-based `line`.
///
/// # Errors
///
/// Returns the first [`LedgerError`] the row violates.
pub(crate) fn parse_row(line: usize, row: &str) -> Result<MutationRow, LedgerError> {
    let fields: Vec<&str> = row.split('\t').collect();
    let [
        case,
        record,
        base,
        operation,
        offset,
        span,
        parameter,
        posture,
        outcome,
        stage,
        _req,
    ] = fields.as_slice()
    else {
        return Err(LedgerError::FieldCount {
            line,
            observed: fields.len(),
        });
    };
    let record = parse_record(line, record)?;
    let offset = canonical_usize(line, "offset", offset)?;
    let span_length = canonical_usize(line, "span_length", span)?;
    let parameter = decode_hex(parameter).map_err(|_source| LedgerError::ParameterHex { line })?;
    if parameter.len() != span_length {
        return Err(LedgerError::ParameterWidth {
            line,
            span_length,
            observed: parameter.len(),
        });
    }
    require_in_record(line, record, offset, span_length)?;
    Ok(MutationRow {
        case: (*case).to_owned(),
        record,
        base_fixture: parse_fixture(line, base)?,
        operation: parse_operation(line, operation)?,
        offset,
        parameter,
        checksum_posture: parse_posture(line, posture)?,
        expected_outcome: (*outcome).to_owned(),
        stage: parse_stage(line, stage)?,
    })
}

const fn require_in_record(
    line: usize,
    record: Record,
    offset: usize,
    span_length: usize,
) -> Result<(), LedgerError> {
    let record_end = record_end(record);
    match offset.checked_add(span_length) {
        Some(end) if span_length > 0 && end <= record_end => Ok(()),
        _ => Err(LedgerError::OffsetOutOfRange {
            line,
            offset,
            span_length,
            record_end,
        }),
    }
}

fn canonical_usize(line: usize, column: &'static str, text: &str) -> Result<usize, LedgerError> {
    text.parse::<usize>()
        .ok()
        .filter(|value| value.to_string() == text)
        .ok_or_else(|| LedgerError::NoncanonicalInteger {
            line,
            column,
            observed: text.to_owned(),
        })
}

fn unknown(line: usize, column: &'static str, observed: &str) -> LedgerError {
    LedgerError::UnknownValue {
        line,
        column,
        observed: observed.to_owned(),
    }
}

fn parse_record(line: usize, text: &str) -> Result<Record, LedgerError> {
    match text {
        "segment-header" => Ok(Record::SegmentHeader),
        other => Err(unknown(line, "record", other)),
    }
}

fn parse_fixture(line: usize, text: &str) -> Result<BaseFixture, LedgerError> {
    match text {
        "empty-segment.hex" => Ok(BaseFixture::EmptySegment),
        "one-zero-segment.hex" => Ok(BaseFixture::OneZeroSegment),
        other => Err(unknown(line, "base_fixture", other)),
    }
}

fn parse_operation(line: usize, text: &str) -> Result<Operation, LedgerError> {
    match text {
        "replace-v1" => Ok(Operation::Replace),
        "xor-v1" => Ok(Operation::Xor),
        other => Err(unknown(line, "operation", other)),
    }
}

fn parse_posture(line: usize, text: &str) -> Result<ChecksumPosture, LedgerError> {
    match text {
        "preserve-v1" => Ok(ChecksumPosture::Preserve),
        "recompute-v1" => Ok(ChecksumPosture::Recompute),
        other => Err(unknown(line, "checksum_posture", other)),
    }
}

fn parse_stage(line: usize, text: &str) -> Result<Stage, LedgerError> {
    match text {
        "framing" => Ok(Stage::Framing),
        "checksum" => Ok(Stage::Checksum),
        "identity" => Ok(Stage::Identity),
        "binding" => Ok(Stage::Binding),
        other => Err(unknown(line, "stage", other)),
    }
}

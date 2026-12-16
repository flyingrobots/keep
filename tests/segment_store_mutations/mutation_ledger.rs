//! This module owns parsing and admission of the frozen
//! `keep.segment-store-mutations/v1` ledger.
//!
//! The ledger is the oracle: every row names a field mutation and the exact
//! typed refusal it must produce. The parser refuses malformed ledgers with a
//! typed [`LedgerError`] so a damaged table cannot silently skip a row.
#![allow(
    clippy::redundant_pub_crate,
    dead_code,
    reason = "ledger accessors are shared by several integration-test binaries"
)]

use std::collections::BTreeSet;

use crate::support::decode_hex;

/// The frozen segment-store mutation ledger.
pub(crate) const LEDGER: &str = include_str!("../../conformance/segment-store/v1/mutations.tsv");
const SCHEMA: &str = "keep.segment-store-mutations/v1";
const COLUMNS: &str = "case\trecord\tbase_fixture\toperation\toffset\tspan_length\tparameter\tchecksum_posture\texpected_outcome\tstage\trequirement";
const EMPTY_SEGMENT_HEX: &str =
    include_str!("../../conformance/segment-store/v1/empty-segment.hex");
const ONE_ZERO_SEGMENT_HEX: &str =
    include_str!("../../conformance/segment-store/v1/one-zero-segment.hex");

/// A typed refusal of a malformed ledger.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum LedgerError {
    /// The ledger does not end in exactly one LF, or contains CR.
    LineTermination,
    /// The first line is not the schema name.
    Schema { observed: String },
    /// The second line is not the exact column list.
    Columns { observed: String },
    /// A row does not have exactly eleven fields.
    FieldCount { line: usize, observed: usize },
    /// A closed-vocabulary column holds an unknown value.
    UnknownValue {
        line: usize,
        column: &'static str,
        observed: String,
    },
    /// An integer column is not canonical unsigned decimal.
    NoncanonicalInteger {
        line: usize,
        column: &'static str,
        observed: String,
    },
    /// The parameter is not lowercase hexadecimal.
    ParameterHex { line: usize },
    /// The parameter width disagrees with `span_length`.
    ParameterWidth {
        line: usize,
        span_length: usize,
        observed: usize,
    },
    /// The span leaves the record the row names.
    OffsetOutOfRange {
        line: usize,
        offset: usize,
        span_length: usize,
        record_end: usize,
    },
    /// A `case` value repeats.
    DuplicateCase { line: usize, case: String },
    /// Rows are not sorted by `case` within `record`.
    Unsorted {
        line: usize,
        previous: String,
        observed: String,
    },
    /// A frozen fixture could not be decoded.
    Fixture { name: &'static str },
}

/// The durable record a row mutates.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Record {
    /// The 64-byte segment header at offset 0.
    SegmentHeader,
}

/// The frozen fixture a row starts from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BaseFixture {
    /// `empty-segment.hex`.
    EmptySegment,
    /// `one-zero-segment.hex`.
    OneZeroSegment,
}

/// The byte operation a row applies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    /// Replace the span with the parameter bytes.
    Replace,
    /// XOR the span with the parameter bytes.
    Xor,
}

/// Whether the segment seal is recomputed after the mutation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ChecksumPosture {
    /// Every existing checksum and digest byte is left unchanged.
    Preserve,
    /// The segment digest and seal checksum are recomputed by the test oracle.
    Recompute,
}

/// The documented check stage the refusal belongs to (see the README).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Stage {
    /// Fixed-width structure, versions, flags, bounds and reserved bytes.
    Framing,
    /// A checksum or digest disagreement.
    Checksum,
    /// A logical identity disagreement.
    Identity,
    /// A cross-record binding disagreement.
    Binding,
}

/// One admitted ledger row.
#[derive(Debug)]
pub(crate) struct MutationRow {
    pub(crate) case: String,
    pub(crate) record: Record,
    pub(crate) base_fixture: BaseFixture,
    pub(crate) operation: Operation,
    pub(crate) offset: usize,
    pub(crate) parameter: Vec<u8>,
    pub(crate) checksum_posture: ChecksumPosture,
    pub(crate) expected_outcome: String,
    pub(crate) stage: Stage,
}

impl BaseFixture {
    /// Decodes the frozen fixture bytes.
    pub(crate) fn bytes(self) -> Result<Vec<u8>, LedgerError> {
        let (name, hex) = match self {
            Self::EmptySegment => ("empty-segment.hex", EMPTY_SEGMENT_HEX),
            Self::OneZeroSegment => ("one-zero-segment.hex", ONE_ZERO_SEGMENT_HEX),
        };
        hex.strip_suffix('\n')
            .and_then(|canonical| decode_hex(canonical).ok())
            .ok_or(LedgerError::Fixture { name })
    }
}

impl Record {
    /// Returns the exclusive end of the record's byte range in its fixture.
    const fn end(self) -> usize {
        match self {
            Self::SegmentHeader => keep::SegmentHeader::ENCODED_LENGTH,
        }
    }
}

/// Parses and admits every row of a ledger text.
///
/// # Errors
///
/// Returns the first [`LedgerError`] in line order.
pub(crate) fn parse_ledger(text: &str) -> Result<Vec<MutationRow>, LedgerError> {
    let body = text
        .strip_suffix('\n')
        .filter(|body| !body.ends_with('\n') && !body.contains('\r'))
        .ok_or(LedgerError::LineTermination)?;
    let mut lines = body.split('\n');
    expect_line(lines.next(), SCHEMA, |observed| LedgerError::Schema {
        observed,
    })?;
    expect_line(lines.next(), COLUMNS, |observed| LedgerError::Columns {
        observed,
    })?;
    let mut rows: Vec<MutationRow> = Vec::new();
    let mut cases = BTreeSet::new();
    for (line, row) in (3..).zip(lines) {
        let parsed = crate::mutation_ledger_row::parse_row(line, row)?;
        if !cases.insert(parsed.case.clone()) {
            return Err(LedgerError::DuplicateCase {
                line,
                case: parsed.case,
            });
        }
        require_sorted(line, rows.last(), &parsed)?;
        rows.push(parsed);
    }
    Ok(rows)
}

/// Counts ledger data lines without the parser, so a parser that drops a row
/// cannot also lower the expected execution count.
#[must_use]
pub(crate) fn raw_row_count(text: &str) -> usize {
    text.lines().skip(2).count()
}

/// Counts raw ledger data lines whose `record` column is `record`.
#[must_use]
pub(crate) fn raw_record_row_count(text: &str, record: &str) -> usize {
    text.lines()
        .skip(2)
        .filter(|line| line.split('\t').nth(1) == Some(record))
        .count()
}

pub(crate) const fn record_end(record: Record) -> usize {
    record.end()
}

fn expect_line(
    observed: Option<&str>,
    expected: &str,
    refusal: impl FnOnce(String) -> LedgerError,
) -> Result<(), LedgerError> {
    match observed {
        Some(line) if line == expected => Ok(()),
        other => Err(refusal(other.unwrap_or_default().to_owned())),
    }
}

fn require_sorted(
    line: usize,
    previous: Option<&MutationRow>,
    row: &MutationRow,
) -> Result<(), LedgerError> {
    match previous {
        Some(prior) if (prior.record, prior.case.as_str()) >= (row.record, row.case.as_str()) => {
            Err(LedgerError::Unsorted {
                line,
                previous: prior.case.clone(),
                observed: row.case.clone(),
            })
        }
        _ => Ok(()),
    }
}

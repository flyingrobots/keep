//! This module owns rendering a segment refusal as the ledger's
//! `expected_outcome` text: `<record>.<variant>(<field>=<value>,...)`.
//!
//! Every [`SegmentHeaderError`] variant is matched by name with every field
//! bound, so a new variant or field fails to compile here instead of being
//! absorbed by a wildcard. Integers render as canonical decimal and byte arrays
//! as lowercase hexadecimal, so equal text means an equal typed value.
#![allow(
    dead_code,
    reason = "each integration-test binary uses a different subset of renderers"
)]

use std::fmt::Write as _;

use keep::{SegmentHeaderError, SegmentReadError};

/// Renders a complete-segment refusal. Only the enclosing `Header` variant
/// carries a segment-header outcome; any other refusal renders as
/// `segment-read.other(...)`, which no ledger row may name.
#[must_use]
pub(crate) fn segment_read_outcome(error: &SegmentReadError) -> String {
    match error {
        SegmentReadError::Header { source } => segment_header_outcome(source),
        other => format!("segment-read.other({other:?})"),
    }
}

/// Renders a segment-header refusal with its expected and observed fields.
#[must_use]
pub(crate) fn segment_header_outcome(error: &SegmentHeaderError) -> String {
    match *error {
        SegmentHeaderError::WrongLength { expected, observed } => {
            pair("wrong-length", expected, observed)
        }
        SegmentHeaderError::InvalidMagic { expected, observed } => {
            pair("invalid-magic", hex(&expected), hex(&observed))
        }
        SegmentHeaderError::UnsupportedVersion { expected, observed } => {
            pair("unsupported-version", expected, observed)
        }
        SegmentHeaderError::UnknownFlags { expected, observed } => {
            pair("unknown-flags", expected, observed)
        }
        SegmentHeaderError::HeaderLength { expected, observed } => {
            pair("header-length", expected, observed)
        }
        SegmentHeaderError::RecordHeaderLength { expected, observed } => {
            pair("record-header-length", expected, observed)
        }
        SegmentHeaderError::SealLength { expected, observed } => {
            pair("seal-length", expected, observed)
        }
        SegmentHeaderError::ReservedU16 {
            offset,
            expected,
            observed,
        } => {
            format!(
                "segment-header.reserved-u16(offset={offset},expected={expected},observed={observed})"
            )
        }
        SegmentHeaderError::MaximumRecordPayloadLength { expected, observed } => {
            pair("maximum-record-payload-length", expected, observed)
        }
        SegmentHeaderError::MaximumSegmentLength { expected, observed } => {
            pair("maximum-segment-length", expected, observed)
        }
        SegmentHeaderError::MaximumRecordCount { expected, observed } => {
            pair("maximum-record-count", expected, observed)
        }
        SegmentHeaderError::RecordChecksumAlgorithm { expected, observed } => {
            pair("record-checksum-algorithm", expected, observed)
        }
        SegmentHeaderError::SegmentDigestAlgorithm { expected, observed } => {
            pair("segment-digest-algorithm", expected, observed)
        }
        SegmentHeaderError::ReservedBytes {
            offset,
            expected,
            observed,
        } => format!(
            "segment-header.reserved-bytes(offset={offset},expected={},observed={})",
            hex(&expected),
            hex(&observed)
        ),
    }
}

fn pair(
    variant: &str,
    expected: impl std::fmt::Display,
    observed: impl std::fmt::Display,
) -> String {
    format!("segment-header.{variant}(expected={expected},observed={observed})")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _infallible = write!(text, "{byte:02x}");
        text
    })
}

//! Runtime refusal laws for duplicate records followed by an incomplete tail.

#[path = "recovery_duplicate_tail/generated_sweep.rs"]
mod generated_sweep;
#[path = "recovery_duplicate_tail/limit_laws.rs"]
mod limit_laws;
#[path = "recovery_duplicate_tail/planning_laws.rs"]
pub mod planning_laws;
#[path = "recovery_duplicate_tail/precedence_laws.rs"]
mod precedence_laws;
#[path = "recovery_duplicate_tail/stage_outcome.rs"]
pub mod stage_outcome;
mod support;

use std::error::Error;

use keep::{SegmentReadPolicy, SegmentRecordHeader, classify_recovery_segment_stage};

use stage_outcome::{DuplicateCoordinates, duplicate_cause};

const ONE_ZERO_SEGMENT_HEX: &str =
    include_str!("../conformance/segment-store/v1/one-zero-segment.hex");
const PARTIAL_RECORD_HEADER_HEX: &str =
    include_str!("fixtures/recovery/duplicate-records-partial-record-header.hex");
const PARTIAL_RECORD_PAYLOAD_HEX: &str =
    include_str!("fixtures/recovery/duplicate-records-partial-record-payload.hex");
const PARTIAL_SEAL_HEX: &str = include_str!("fixtures/recovery/duplicate-records-partial-seal.hex");

/// Version-one fixed segment-header length.
const HEADER_LENGTH: usize = 64;
/// End of the one-zero record: the header plus one 145-byte record.
const RECORD_END: usize = 209;
/// End of two copies of the one-zero record.
const DUPLICATE_END: usize = 354;

// Size: small. Oracle: KEEP-RECOVERY-010 and the v1 record layout: a 64-byte
// header and 145-byte one-zero records put the copies at offsets 64 and 209.
// This control passes before and after the correction; it pins the refusal the
// tail laws below must reproduce.
#[test]
fn duplicate_records_without_a_tail_refuse_with_both_coordinates() -> Result<(), Box<dyn Error>> {
    let tailed = retained(PARTIAL_SEAL_HEX)?;
    let bytes = tailed.get(..DUPLICATE_END).ok_or("fixture lacks records")?;
    let error = classify_recovery_segment_stage(bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("duplicate records were classified as reusable")?;
    assert_eq!(duplicate_cause(&error), Some(one_zero_duplicate()?));
    Ok(())
}

// Size: small. Oracle: as the control; one byte of a third record header
// follows. Delete only if a stronger public law subsumes this counterexample.
#[test]
fn duplicate_records_before_a_partial_record_header_refuse_classification()
-> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_RECORD_HEADER_HEX)?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("duplicate records before a partial record header became truncation")?;
    assert_eq!(duplicate_cause(&error), Some(one_zero_duplicate()?));
    Ok(())
}

// Size: small. Oracle: as the control; a canonical record header and part of
// its payload follow. Delete only if a stronger public law subsumes this.
#[test]
fn duplicate_records_before_a_partial_record_payload_refuse_classification()
-> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_RECORD_PAYLOAD_HEX)?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("duplicate records before a partial record payload became truncation")?;
    assert_eq!(duplicate_cause(&error), Some(one_zero_duplicate()?));
    Ok(())
}

// Size: small. Oracle: as the control; the 16-byte canonical seal magic
// follows. Delete only if a stronger public law subsumes this counterexample.
#[test]
fn duplicate_records_before_a_partial_seal_refuse_classification() -> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_SEAL_HEX)?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("duplicate records before a partial seal became truncation")?;
    assert_eq!(duplicate_cause(&error), Some(one_zero_duplicate()?));
    Ok(())
}

// Size: small. Oracle: the canonical one-zero conformance segment. Each
// retained input must be exactly its header, two copies of its record, and
// the documented tail, so the fixtures cannot drift from the format vectors.
#[test]
fn retained_counterexamples_are_canonical_bytes_with_one_repeated_record()
-> Result<(), Box<dyn Error>> {
    let canonical = retained(ONE_ZERO_SEGMENT_HEX)?;
    let record = canonical
        .get(HEADER_LENGTH..RECORD_END)
        .ok_or("canonical segment lacks its record")?;
    let seal = canonical
        .get(RECORD_END..)
        .ok_or("canonical segment lacks its seal")?;
    let duplicated = [canonical.get(..RECORD_END).ok_or("missing prefix")?, record].concat();

    let header_tail = record.get(..1).ok_or("missing record byte")?;
    let payload_tail = record.get(..120).ok_or("missing record prefix")?;
    let seal_tail = seal.get(..16).ok_or("missing seal magic")?;
    assert_eq!(
        retained(PARTIAL_RECORD_HEADER_HEX)?,
        [duplicated.as_slice(), header_tail].concat()
    );
    assert_eq!(
        retained(PARTIAL_RECORD_PAYLOAD_HEX)?,
        [duplicated.as_slice(), payload_tail].concat()
    );
    assert_eq!(
        retained(PARTIAL_SEAL_HEX)?,
        [duplicated.as_slice(), seal_tail].concat()
    );
    Ok(())
}

fn retained(hex: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(support::decode_hex(hex.trim())?)
}

/// The refusal every retained input must produce.
///
/// The identity is read from the canonical record header by the public header
/// decoder, not by the classifier under test.
fn one_zero_duplicate() -> Result<DuplicateCoordinates, Box<dyn Error>> {
    let canonical = retained(ONE_ZERO_SEGMENT_HEX)?;
    let header = canonical
        .get(HEADER_LENGTH..HEADER_LENGTH + SegmentRecordHeader::ENCODED_LENGTH)
        .ok_or("canonical segment lacks its record header")?;
    Ok(DuplicateCoordinates {
        identity: SegmentRecordHeader::decode(header)?.identity(),
        first_index: 0,
        duplicate_index: 1,
        first_offset: 64,
        duplicate_offset: 209,
    })
}

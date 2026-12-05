//! Diagnostic precedence when duplicate records precede contradictory framing.
//!
//! The classifier reports the first contradiction in its fixed order: tail
//! framing, then record decoding, then duplicate identities. Each law here
//! holds before and after the duplicate-tail correction; it pins that the
//! correction did not replace an existing diagnosis or admit a truncation.

use std::error::Error;

use keep::{
    RecoverySegmentStageError, SegmentReadError, SegmentReadPolicy, SegmentRecordDecodeError,
    SegmentRecordHeaderError, SegmentSealError, classify_recovery_segment_stage,
};

use super::{DUPLICATE_END, HEADER_LENGTH, PARTIAL_SEAL_HEX, RECORD_END, retained};

/// Two copies of the one-zero record followed by `tail`.
fn duplicates_then(tail: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let retained = retained(PARTIAL_SEAL_HEX)?;
    let duplicated = retained
        .get(..DUPLICATE_END)
        .ok_or("fixture lacks records")?;
    Ok([duplicated, tail].concat())
}

// Size: small. Oracle: the v1 seal version is exactly 1 (#171). The partial
// seal carries version 2 after the canonical magic.
#[test]
fn contradictory_partial_seal_after_duplicates_keeps_its_seal_refusal() -> Result<(), Box<dyn Error>>
{
    let bytes = duplicates_then(b"KEEP:SEGMENT:END\x00\x02")?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("contradictory seal after duplicates was admitted")?;
    let RecoverySegmentStageError::Seal { source } = error else {
        return Err(format!("wrong refusal boundary: {error:?}").into());
    };
    assert_eq!(
        source,
        SegmentSealError::UnsupportedVersion {
            expected: 1,
            observed: 2
        }
    );
    Ok(())
}

// Size: small. Oracle: every tail starts with the record or seal magic; 0xFF
// begins neither, and the absent magic bytes are reported as canonical.
#[test]
fn contradictory_partial_record_header_after_duplicates_keeps_its_header_refusal()
-> Result<(), Box<dyn Error>> {
    let bytes = duplicates_then(&[0xFF])?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("contradictory record header after duplicates was admitted")?;
    let RecoverySegmentStageError::Record {
        source:
            SegmentReadError::RecordHeader {
                record_index,
                offset,
                source,
            },
    } = error
    else {
        return Err(format!("wrong refusal boundary: {error:?}").into());
    };
    assert_eq!((record_index, offset), (2, 354));
    assert_eq!(
        source,
        SegmentRecordHeaderError::InvalidMagic {
            expected: *b"KEEP:SEG:RECORD\0",
            observed: *b"\xFFEEP:SEG:RECORD\0",
        }
    );
    Ok(())
}

// Size: small. Oracle: a record whose stored checksum byte is flipped fails
// its checksum at its own coordinates (third record, offset 354).
#[test]
fn corrupt_complete_record_after_duplicates_keeps_its_record_refusal() -> Result<(), Box<dyn Error>>
{
    let retained = retained(PARTIAL_SEAL_HEX)?;
    let mut record = retained
        .get(HEADER_LENGTH..RECORD_END)
        .ok_or("fixture lacks its record")?
        .to_vec();
    *record.last_mut().ok_or("record is empty")? ^= 1;
    let bytes = duplicates_then(&record)?;
    let error = classify_recovery_segment_stage(&bytes, SegmentReadPolicy::MAXIMUM)
        .err()
        .ok_or("corrupt record after duplicates was admitted")?;
    let RecoverySegmentStageError::Record {
        source:
            SegmentReadError::RecordDecode {
                record_index,
                offset,
                source: SegmentRecordDecodeError::ChecksumMismatch { .. },
            },
    } = error
    else {
        return Err(format!("wrong refusal boundary: {error:?}").into());
    };
    assert_eq!((record_index, offset), (2, 354));
    Ok(())
}

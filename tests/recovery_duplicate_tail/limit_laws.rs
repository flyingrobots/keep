//! Record-limit boundary laws for duplicate records before a partial seal.
//!
//! The retained stage holds two identical records. The record-count limit is
//! enforced as each record is walked, before the identity index is built.

use std::error::Error;

use keep::{
    LayoutEntryLimit, RecoverySegmentStageError, SegmentReadError, SegmentReadPolicy,
    SegmentRecordLimit, classify_recovery_segment_stage,
};

use super::stage_outcome::duplicate_cause;
use super::{PARTIAL_SEAL_HEX, one_zero_duplicate, retained};

fn policy(record_limit: u32) -> Result<SegmentReadPolicy, Box<dyn Error>> {
    Ok(SegmentReadPolicy::new(
        SegmentRecordLimit::new(record_limit)?,
        LayoutEntryLimit::MAXIMUM,
    ))
}

// Size: small. Oracle: KEEP-RECOVERY-010 keeps resource-limit excess a typed
// refusal; the second of two records exceeds a limit of one before any
// identity is compared.
#[test]
fn duplicate_records_above_the_record_limit_refuse_on_the_limit() -> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_SEAL_HEX)?;
    let error = classify_recovery_segment_stage(&bytes, policy(1)?)
        .err()
        .ok_or("two records under a limit of one were admitted")?;
    let RecoverySegmentStageError::Record {
        source: SegmentReadError::RecordCountLimit { maximum, observed },
    } = error
    else {
        return Err(format!("wrong refusal boundary: {error:?}").into());
    };
    assert_eq!((maximum, observed), (1, 2));
    Ok(())
}

// Size: small. Oracle: two records fit a limit of two exactly, so the limit
// does not refuse and the duplicate at offsets 64 and 209 must.
#[test]
fn duplicate_records_at_the_record_limit_refuse_as_duplicates() -> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_SEAL_HEX)?;
    let error = classify_recovery_segment_stage(&bytes, policy(2)?)
        .err()
        .ok_or("duplicate records at the record limit became truncation")?;
    assert_eq!(duplicate_cause(&error), Some(one_zero_duplicate()?));
    Ok(())
}

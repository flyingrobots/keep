//! The generic port laws run against the non-durable reference backend.

use std::error::Error;
use std::io::Cursor;

use crate::store::read_laws::{
    RefusalOracle, absence_refuses, ranges_exactly, reconstructs_exactly,
};
use crate::store::{ContentReads, ContentStaging, StagedByteLimit, StagedContent, StagingLimits};
use crate::{
    BlobHasher, ByteLength, ByteOffset, ByteRange, IngestionError, LayoutEntryLimit,
    RangePlanError, RangeReadError, ReconstructionError, ReferenceStore, ReferenceStoreCapacity,
};

const REFERENCE_ORACLE: RefusalOracle<ReferenceStore> = RefusalOracle {
    past_end: |refusal| {
        matches!(
            refusal,
            RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })
        )
    },
    absent: |refusal| matches!(refusal, ReconstructionError::BlobMissing { .. }),
};

fn content() -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..192 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

#[test]
fn reference_backend_satisfies_the_read_laws_through_the_port() -> Result<(), Box<dyn Error>> {
    let content = content();
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(4 * 1024 * 1024));
    let staged = ContentStaging::stage(
        &mut store,
        &mut Cursor::new(&content),
        StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
    )?;
    let receipt = StagedContent::commit(staged)?;
    let (target, layout_id) = (receipt.target(), receipt.layout_id());
    reconstructs_exactly(&store, target, layout_id, &content)?;
    ranges_exactly(
        &store,
        &REFERENCE_ORACLE,
        target,
        &content,
        &[
            ByteRange::new(ByteOffset::new(0), ByteLength::new(1))?,
            ByteRange::new(ByteOffset::new(65_000), ByteLength::new(5_000))?,
            ByteRange::new(ByteOffset::new(150_000), ByteLength::new(42 * 1024))?,
        ],
    )?;
    absence_refuses(&store, &REFERENCE_ORACLE, BlobHasher::new().finish())?;
    Ok(())
}

#[test]
fn the_byte_limit_refuses_at_the_read_that_would_cross_it() -> Result<(), Box<dyn Error>> {
    let content = content();
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(4 * 1024 * 1024));
    let limit = StagedByteLimit::new(u64::try_from(content.len())?.saturating_sub(1));
    let refusal = ContentStaging::stage(
        &mut store,
        &mut Cursor::new(&content),
        StagingLimits::new(LayoutEntryLimit::MAXIMUM, limit),
    )
    .err()
    .ok_or("a source over the byte limit was staged")?;
    let IngestionError::ByteLimitExceeded {
        limit: observed,
        accepted,
        incoming,
    } = refusal
    else {
        return Err(format!("expected a byte-limit refusal, observed {refusal}").into());
    };
    assert_eq!(observed, limit);
    assert!(accepted <= limit.get());
    assert!(
        accepted
            .checked_add(u64::try_from(incoming)?)
            .ok_or("overflow")?
            > limit.get()
    );
    let exact = StagedByteLimit::new(u64::try_from(content.len())?);
    let staged = ContentStaging::stage(
        &mut store,
        &mut Cursor::new(&content),
        StagingLimits::new(LayoutEntryLimit::MAXIMUM, exact),
    )?;
    let target = staged.target();
    drop(staged);
    assert!(!ContentReads::contains_blob(&store, target)?);
    Ok(())
}

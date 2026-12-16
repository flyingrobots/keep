//! The reference store passes the published read laws as an ordinary
//! adapter: through `keep::` public items, with its own refusal oracle.
//!
//! Size: small. Oracle: specified; the fixture bytes are generated here,
//! independently of the store, and the absent identity is the hash of
//! bytes that were never staged.

use std::error::Error;
use std::io::Cursor;

use keep::conformance::read_laws::{
    RefusalOracle, absence_refuses, ranges_exactly, reconstructs_exactly,
};
use keep::{
    BlobId, ContentStaging, LayoutEntryLimit, LayoutId, RangePlanError, RangeReadError,
    ReconstructionError, ReferenceStore, ReferenceStoreCapacity, StagedContent, StagingLimits,
};

use super::law_outcome::{TestResult, generated_content, range};

const REFERENCE_ORACLE: RefusalOracle<ReferenceStore> = RefusalOracle {
    past_end: |refusal| {
        matches!(
            refusal,
            RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })
        )
    },
    absent: |refusal| matches!(refusal, ReconstructionError::BlobMissing { .. }),
};

/// The length of the multi-chunk fixture.
const LONG: usize = 192 * 1024;

/// A reference store holding exactly `content`, with its identities.
fn holding(content: &[u8]) -> Result<(ReferenceStore, BlobId, LayoutId), Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(4 * 1024 * 1024));
    let staged = ContentStaging::stage(
        &mut store,
        &mut Cursor::new(content),
        StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
    )?;
    let receipt = StagedContent::commit(staged)?;
    let (target, layout_id) = (receipt.target(), receipt.layout_id());
    Ok((store, target, layout_id))
}

#[test]
fn the_reference_store_reconstructs_exactly() -> TestResult {
    let content = generated_content(LONG);
    let (store, target, layout_id) = holding(&content)?;
    reconstructs_exactly(&store, target, layout_id, &content)?;
    Ok(())
}

#[test]
fn the_reference_store_ranges_exactly() -> TestResult {
    let content = generated_content(LONG);
    let (store, target, _) = holding(&content)?;
    let ranges = [
        range(0, 1)?,
        range(65_000, 5_000)?,
        range(150_000, 42 * 1024)?,
        range(0, 0)?,
        range(u64::try_from(LONG)?, 0)?,
    ];
    ranges_exactly(&store, &REFERENCE_ORACLE, target, &content, &ranges)?;
    Ok(())
}

#[test]
fn the_reference_store_refuses_absence() -> TestResult {
    let content = generated_content(LONG);
    let (store, _, _) = holding(&content)?;
    let absent = BlobId::hash_bytes(b"bytes the reference store never staged")?;
    absence_refuses(&store, &REFERENCE_ORACLE, absent)?;
    Ok(())
}

#[test]
fn the_reference_store_passes_the_read_laws_for_the_empty_blob() -> TestResult {
    let (store, target, layout_id) = holding(&[])?;
    reconstructs_exactly(&store, target, layout_id, &[])?;
    ranges_exactly(&store, &REFERENCE_ORACLE, target, &[], &[range(0, 0)?])?;
    let absent = BlobId::hash_bytes(b"bytes the reference store never staged")?;
    absence_refuses(&store, &REFERENCE_ORACLE, absent)?;
    Ok(())
}

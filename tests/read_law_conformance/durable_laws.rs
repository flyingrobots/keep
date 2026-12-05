//! A durable snapshot passes the published read laws as an ordinary
//! adapter, on the platforms that have one.
//!
//! Size: medium; each law builds one store in an owned scratch directory.
//! Oracle: specified; the fixture bytes are generated here, and the store is
//! populated through the production entry points of
//! `tests/support/populated_store.rs`.

use std::error::Error;

use keep::conformance::read_laws::{
    RefusalOracle, absence_refuses, ranges_exactly, reconstructs_exactly,
};
use keep::{
    BlobId, DurableReadError, DurableSnapshot, LayoutId, RangePlanError, RangeReadError,
    ReaderAttemptLimit, StoreExpectation,
};

use super::durable_sandbox::TestDirectory;
use super::law_outcome::{TestResult, generated_content, range};
use super::populated_store::{self, FirstCatalogRecords, StoreAdmission};

const DURABLE_ORACLE: RefusalOracle<DurableSnapshot> = RefusalOracle {
    past_end: |refusal| {
        matches!(refusal, DurableReadError::RangeRead(source)
            if matches!(source.as_ref(), RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })))
    },
    absent: |refusal| matches!(refusal, DurableReadError::BlobMissing { .. }),
};

/// The length of the multi-chunk fixture.
const LONG: usize = 192 * 1024;

/// A retained store holding exactly `content`, opened as a snapshot. The
/// sandbox is returned so the store outlives the reads.
struct Retained {
    _sandbox: TestDirectory,
    snapshot: DurableSnapshot,
    target: BlobId,
    layout_id: LayoutId,
}

fn retained(name: &str, content: &[u8]) -> Result<Retained, Box<dyn Error>> {
    let sandbox = TestDirectory::create(&format!("read-law-conformance-{name}"))?;
    let _created = populated_store::create(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        &[content],
        FirstCatalogRecords::Complete,
    )?;
    let _retained = populated_store::retain(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        b"read-law-conformance",
        &[content],
    )?;
    let identified = populated_store::identify(content)?;
    let snapshot = DurableSnapshot::open(
        sandbox.path(),
        populated_store::policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    Ok(Retained {
        _sandbox: sandbox,
        snapshot,
        target: identified.target,
        layout_id: identified.record.id(),
    })
}

#[test]
fn a_durable_snapshot_reconstructs_exactly() -> TestResult {
    let content = generated_content(LONG);
    let store = retained("reconstructs", &content)?;
    reconstructs_exactly(&store.snapshot, store.target, store.layout_id, &content)?;
    Ok(())
}

#[test]
fn a_durable_snapshot_ranges_exactly() -> TestResult {
    let content = generated_content(LONG);
    let store = retained("ranges", &content)?;
    let ranges = [
        range(0, 1)?,
        range(65_000, 5_000)?,
        range(150_000, 42 * 1024)?,
        range(0, 0)?,
        range(u64::try_from(LONG)?, 0)?,
    ];
    ranges_exactly(
        &store.snapshot,
        &DURABLE_ORACLE,
        store.target,
        &content,
        &ranges,
    )?;
    Ok(())
}

#[test]
fn a_durable_snapshot_refuses_absence() -> TestResult {
    let content = generated_content(LONG);
    let store = retained("absence", &content)?;
    let absent = BlobId::hash_bytes(b"bytes the durable store never retained")?;
    absence_refuses(&store.snapshot, &DURABLE_ORACLE, absent)?;
    Ok(())
}

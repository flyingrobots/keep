//! A durable snapshot serves each frozen `LayoutId` with the exact source
//! bytes of its case.
//!
//! Size: medium; each law builds one store in an owned scratch directory.
//! Oracle: derived; the `layout_id` column of
//! `conformance/layout/v1/layouts.tsv` names the layout, and the row's
//! recipe names the bytes. The store is populated through the production
//! entry points of `tests/support/populated_store.rs`; no durable writer
//! implements `ContentStaging` yet (#82), so the durable half is a read law.

use std::error::Error;

use keep::{ContentReads, DurableSnapshot, LayoutId, ReaderAttemptLimit, StoreExpectation};

use super::durable_sandbox::TestDirectory;
use super::frozen_layout_case::FrozenLayoutCase;
use super::populated_store::{self, FirstCatalogRecords, StoreAdmission};

type TestResult = Result<(), Box<dyn Error>>;

/// A retained store holding exactly `source`, built by the production writers.
fn populated(name: &str, source: &[u8]) -> Result<TestDirectory, Box<dyn Error>> {
    let sandbox = TestDirectory::create(&format!("adapter-layout-identity-{name}"))?;
    let _created = populated_store::create(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        &[source],
        FirstCatalogRecords::Complete,
    )?;
    let _retained = populated_store::retain(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        b"adapter-layout-identity",
        &[source],
    )?;
    Ok(sandbox)
}

/// Backend-neutral: asks the view for exactly `layout_id` through the port.
fn serve<R: ContentReads>(
    view: &R,
    layout_id: LayoutId,
) -> Result<Vec<u8>, R::ReconstructionError> {
    let mut output = Vec::new();
    let _receipt = view.reconstruct_layout(layout_id, &mut output)?;
    Ok(output)
}

/// Requires a durable snapshot of the named case to serve its frozen identity.
fn require_frozen_identity(name: &str) -> TestResult {
    let case = FrozenLayoutCase::named(name)?;
    let sandbox = populated(name, case.source())?;
    let snapshot = DurableSnapshot::open(
        sandbox.path(),
        populated_store::policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    let frozen = case.layout_id();
    let served = serve(&snapshot, frozen);
    assert!(
        served.is_ok(),
        "the durable snapshot of `{name}` does not serve the frozen layout_id {frozen}: {served:?}"
    );
    let output = served?;
    assert!(
        output == case.source(),
        "the durable snapshot served {} bytes for the frozen layout_id of `{name}` that differ \
         from the {} regenerated source bytes",
        output.len(),
        case.source().len()
    );
    Ok(())
}

#[test]
fn durable_snapshot_serves_the_empty_blob_by_its_frozen_layout_identity() -> TestResult {
    require_frozen_identity("empty")
}

#[test]
fn durable_snapshot_serves_one_zero_byte_by_its_frozen_layout_identity() -> TestResult {
    require_frozen_identity("one-zero")
}

#[test]
fn durable_snapshot_serves_the_hard_maximum_runt_by_its_frozen_layout_identity() -> TestResult {
    require_frozen_identity("max-plus-one-zeros")
}

#[test]
fn durable_snapshot_serves_repeated_chunks_by_their_frozen_layout_identity() -> TestResult {
    require_frozen_identity("zeros-long")
}

//! A durable snapshot serves each frozen `LayoutId` with the exact source
//! bytes of its case, and refuses that identity with one digit changed.
//!
//! Size: medium; each law builds one store in an owned scratch directory.
//! Oracle: derived; the `layout_id` column of
//! `conformance/layout/v1/layouts.tsv` names the layout, and the row's
//! recipe names the bytes.
//!
//! This is a read law. The store is populated through the production entry
//! points of `tests/support/populated_store.rs`, which encode the layout
//! record with the shared codec; no durable writer implements
//! `ContentStaging` yet (#82). The refusal control is what binds the reader
//! to the requested identity: a reader that served whatever it holds would
//! pass the positive assertions and fail there.

use std::error::Error;

use keep::{
    ContentReads, DurableReadError, DurableSnapshot, LayoutId, ReaderAttemptLimit, StoreExpectation,
};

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

/// The receipt and bytes of one served layout, or the view's refusal.
type Served<R> = Result<
    (<R as ContentReads>::ReconstructionReceipt, Vec<u8>),
    <R as ContentReads>::ReconstructionError,
>;

/// Backend-neutral: asks the view for exactly `layout_id` through the port.
fn serve<R: ContentReads>(view: &R, layout_id: LayoutId) -> Served<R> {
    let mut output = Vec::new();
    let receipt = view.reconstruct_layout(layout_id, &mut output)?;
    Ok((receipt, output))
}

/// The identity whose text differs from `frozen` in exactly its last hex digit.
fn one_digit_away(frozen: LayoutId) -> Result<LayoutId, Box<dyn Error>> {
    let mut text = frozen.to_string();
    let replacement = match text.pop() {
        Some('0') => '1',
        Some(_) => '0',
        None => return Err("layout identity text is empty".into()),
    };
    text.push(replacement);
    Ok(text.parse()?)
}

/// Requires the snapshot to serve `frozen` with exactly `source`.
fn require_served(name: &str, snapshot: &DurableSnapshot, frozen: LayoutId, source: &[u8]) {
    let served = serve(snapshot, frozen);
    assert!(
        matches!(&served, Ok((receipt, _)) if receipt.receipt().layout_id() == frozen),
        "the durable snapshot of `{name}` does not serve the frozen layout_id {frozen} under \
         that identity: {:?}",
        served.as_ref().map(|(receipt, _)| receipt)
    );
    assert!(
        matches!(&served, Ok((_, output)) if output == source),
        "the durable snapshot of `{name}` served bytes for the frozen layout_id that differ \
         from the {} regenerated source bytes",
        source.len()
    );
}

/// Requires the snapshot to refuse `absent` as exactly that missing layout.
fn require_refused(name: &str, snapshot: &DurableSnapshot, absent: LayoutId) {
    let refused = serve(snapshot, absent);
    assert!(
        matches!(&refused, Err(DurableReadError::LayoutMissing { requested }) if *requested == absent),
        "the durable snapshot of `{name}` did not refuse {absent}, one digit from the frozen \
         layout_id, as LayoutMissing: {:?}",
        refused.as_ref().map(|(receipt, _)| receipt)
    );
}

/// Requires a durable snapshot of the named case to serve its frozen identity
/// and no neighbouring one.
fn require_frozen_identity(name: &str) -> TestResult {
    let case = FrozenLayoutCase::named(name)?;
    let sandbox = populated(name, case.source())?;
    let snapshot = DurableSnapshot::open(
        sandbox.path(),
        populated_store::policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    require_served(name, &snapshot, case.layout_id(), case.source());
    require_refused(name, &snapshot, one_digit_away(case.layout_id())?);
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

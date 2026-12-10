//! This module owns the Golden File Worldline's sandboxed populated stores.
//!
//! Construction belongs to the shared `tests/support` builder; this module
//! owns only the sandbox and the worldline retention namespace.

use std::error::Error;

use super::durable_sandbox::TestDirectory;
use keep::{
    AdmittedLayout, AdmittedSegmentRecord, BlobId, LayoutEntryLimit, RegisteredStorageProfile,
};

use super::populated_store::{self, FirstCatalogRecords, StoreAdmission, select_records};
pub(super) use super::populated_store::{identify, policy};

type TestResult<T> = Result<T, Box<dyn Error>>;

/// A store holding `contents` with one "worldline" root that retains them all.
pub(super) fn build(name: &str, contents: &[&[u8]]) -> TestResult<TestDirectory> {
    let sandbox = created(name, contents, FirstCatalogRecords::Complete)?;
    let _receipt = populated_store::retain(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        b"worldline",
        contents,
    )?;
    Ok(sandbox)
}

/// An unretained store whose catalog holds `content`'s layout but no chunk.
pub(super) fn build_missing_chunk(name: &str, content: &[u8]) -> TestResult<TestDirectory> {
    created(name, &[content], FirstCatalogRecords::LayoutsOnly)
}

/// An unretained store whose catalog holds `content`'s layout and only chunk `index`.
pub(super) fn build_selected_chunk(
    name: &str,
    content: &[u8],
    index: usize,
) -> TestResult<TestDirectory> {
    let selected = identify(content)?
        .spans
        .get(index)
        .ok_or("selected chunk absent")?
        .id();
    created(name, &[content], FirstCatalogRecords::OnlyChunk(selected))
}

/// An unretained store holding `neighbour` completely, plus correctly framed
/// chunks of `realized` under a canonical layout that claims `claimed` instead.
///
/// Every record passes framing, checksum and identity admission; only the
/// complete blob hash can expose the contradiction.
pub(super) fn build_contradicting(
    name: &str,
    claimed: BlobId,
    realized: &[u8],
    neighbour: &[u8],
) -> TestResult<TestDirectory> {
    let neighbour_identity = identify(neighbour)?;
    let realized_spans = identify(realized)?.spans;
    let forged = AdmittedLayout::from_spans(
        claimed,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        realized_spans.clone(),
        LayoutEntryLimit::MAXIMUM,
    )?
    .encode_record()?;
    let mut records = select_records(
        [(neighbour, &neighbour_identity)],
        FirstCatalogRecords::Complete,
    )?;
    for span in &realized_spans {
        let start = usize::try_from(span.offset().get())?;
        let end = usize::try_from(span.end().get())?;
        let chunk = realized.get(start..end).ok_or("chunk outside source")?;
        records.push(AdmittedSegmentRecord::for_chunk(chunk)?);
    }
    records.push(AdmittedSegmentRecord::for_layout(&forged)?);
    let sandbox = TestDirectory::create(name)?;
    let _created =
        populated_store::create_from_records(sandbox.path(), StoreAdmission::PLATFORM, records)?;
    Ok(sandbox)
}

fn created(
    name: &str,
    contents: &[&[u8]],
    selection: FirstCatalogRecords,
) -> TestResult<TestDirectory> {
    let sandbox = TestDirectory::create(name)?;
    let _created = populated_store::create(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        contents,
        selection,
    )?;
    Ok(sandbox)
}

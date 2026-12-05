//! A staging adapter stages and commits each frozen case under its frozen
//! `LayoutId`.
//!
//! Size: small. Oracle: derived; the `layout_id` column of
//! `conformance/layout/v1/layouts.tsv`, built independently of the
//! production codec. The staging half is written against the port traits, so
//! a later `ContentStaging` writer runs it unchanged.

use std::error::Error;
use std::io::Cursor;

use keep::{
    CommitReceipt, ContentStaging, LayoutEntryLimit, LayoutId, ReferenceStore,
    ReferenceStoreCapacity, StagedContent, StagingLimits,
};

use super::frozen_layout_case::FrozenLayoutCase;

type TestResult = Result<(), Box<dyn Error>>;

/// Holds the largest frozen source, the 1 MiB `zeros-long`, with headroom.
const REFERENCE_CAPACITY: usize = 2 * 1024 * 1024;

/// The identities one staging reported before and after its commit.
struct PublishedIdentities {
    staged: LayoutId,
    committed: LayoutId,
}

/// Backend-neutral: stages and commits `source` through the port alone.
fn publish<S: ContentStaging>(
    store: &mut S,
    source: &[u8],
) -> Result<PublishedIdentities, Box<dyn Error>> {
    let staged = store.stage(
        &mut Cursor::new(source),
        StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
    )?;
    let staged_id = staged.layout_id();
    let committed = staged.commit()?.layout_id();
    Ok(PublishedIdentities {
        staged: staged_id,
        committed,
    })
}

/// Requires `store` to stage and commit the named case under its frozen identity.
fn require_frozen_identity<S: ContentStaging>(store: &mut S, name: &str) -> TestResult {
    let case = FrozenLayoutCase::named(name)?;
    let published = publish(store, case.source())?;
    assert_eq!(
        published.staged,
        case.layout_id(),
        "the staged identity of `{name}` differs from the frozen layout_id"
    );
    assert_eq!(
        published.committed,
        case.layout_id(),
        "the committed identity of `{name}` differs from the frozen layout_id"
    );
    Ok(())
}

const fn reference_store() -> ReferenceStore {
    ReferenceStore::new(ReferenceStoreCapacity::new(REFERENCE_CAPACITY))
}

#[test]
fn reference_store_publishes_the_empty_blob_under_its_frozen_layout_identity() -> TestResult {
    require_frozen_identity(&mut reference_store(), "empty")
}

#[test]
fn reference_store_publishes_one_zero_byte_under_its_frozen_layout_identity() -> TestResult {
    require_frozen_identity(&mut reference_store(), "one-zero")
}

#[test]
fn reference_store_publishes_the_hard_maximum_runt_under_its_frozen_layout_identity() -> TestResult
{
    require_frozen_identity(&mut reference_store(), "max-plus-one-zeros")
}

#[test]
fn reference_store_publishes_repeated_chunks_under_their_frozen_layout_identity() -> TestResult {
    require_frozen_identity(&mut reference_store(), "zeros-long")
}

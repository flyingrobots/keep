//! This module owns populating the reference store with a content set
//! through the staging half of the port, and reporting the identities its
//! commit receipts name.

use std::error::Error;
use std::io::Cursor;

use keep::{
    CommitReceipt, ContentStaging, LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity,
    StagedContent, StagingLimits,
};

use super::content_set::{ContentSet, GeneratedContent};
use super::subjects::ContentIdentity;

/// Holds one whole content set (under 2 MiB) with headroom.
const REFERENCE_CAPACITY: usize = 4 * 1024 * 1024;

/// A reference store holding exactly the stored contents of one set.
pub(super) struct PopulatedReference {
    /// The populated store.
    pub(super) store: ReferenceStore,
    /// The identities its commit receipts named, in content order.
    pub(super) stored: Vec<ContentIdentity>,
    /// The identities of the absent contents, committed to a separate
    /// scratch store that is then dropped.
    pub(super) absent: Vec<ContentIdentity>,
}

/// Populates a fresh reference store with `contents`.
///
/// # Errors
///
/// Returns the store's staging or commit refusal.
pub(super) fn populate(contents: &ContentSet) -> Result<PopulatedReference, Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(REFERENCE_CAPACITY));
    let stored = commit_each(&mut store, contents.stored())?;
    let mut elsewhere = ReferenceStore::new(ReferenceStoreCapacity::new(REFERENCE_CAPACITY));
    let absent = commit_each(&mut elsewhere, contents.absent())?;
    Ok(PopulatedReference {
        store,
        stored,
        absent,
    })
}

/// Backend-neutral: stages and commits each content through the port alone.
fn commit_each<S: ContentStaging>(
    store: &mut S,
    contents: &[GeneratedContent],
) -> Result<Vec<ContentIdentity>, Box<dyn Error>> {
    let mut identities = Vec::with_capacity(contents.len());
    for content in contents {
        let staged = store.stage(
            &mut Cursor::new(content.bytes()),
            StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
        )?;
        let receipt = staged.commit()?;
        identities.push(ContentIdentity {
            target: receipt.target(),
            layout_id: receipt.layout_id(),
        });
    }
    Ok(identities)
}

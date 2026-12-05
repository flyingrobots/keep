//! This module owns populating a durable store with a content set and
//! opening the snapshot the history is read through.
//!
//! No durable writer implements `ContentStaging` yet (#82), so the durable
//! store is built by the shared builder in `tests/support/populated_store.rs`,
//! which runs only public production entry points and encodes each layout
//! record through the shared codec. One retention root anchors every stored
//! content, so the snapshot's membership answers cover exactly the set the
//! reference store holds. A divergence can therefore come from this builder;
//! a report names the step, not the culprit.

use std::error::Error;

use keep::{DurableSnapshot, ReaderAttemptLimit, StoreExpectation};

use super::content_set::{ContentSet, GeneratedContent};
use super::durable_sandbox::TestDirectory;
use super::populated_store::{self, FirstCatalogRecords, StoreAdmission};
use super::subjects::ContentIdentity;

/// The retention namespace whose one root anchors every stored content.
const NAMESPACE: &[u8] = b"differential-read-histories";

/// A fenced snapshot of a store holding exactly the stored contents of one set.
pub(super) struct PopulatedDurable {
    /// The pinned view. Declared first so it is dropped, and its fence
    /// released, before the sandbox is removed.
    pub(super) snapshot: DurableSnapshot,
    /// The identities the shared builder derived, in content order.
    pub(super) stored: Vec<ContentIdentity>,
    /// The identities of the absent contents, derived and never written.
    pub(super) absent: Vec<ContentIdentity>,
    _sandbox: TestDirectory,
}

/// Builds a store named `name` in owned scratch space and pins one view of it.
///
/// # Errors
///
/// Returns the builder's or the snapshot's refusal.
pub(super) fn populate(
    name: &str,
    contents: &ContentSet,
) -> Result<PopulatedDurable, Box<dyn Error>> {
    let sandbox = TestDirectory::create(name)?;
    let sources = contents
        .stored()
        .iter()
        .map(GeneratedContent::bytes)
        .collect::<Vec<_>>();
    let _created = populated_store::create(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        &sources,
        FirstCatalogRecords::Complete,
    )?;
    let _retained = populated_store::retain(
        sandbox.path(),
        StoreAdmission::PLATFORM,
        NAMESPACE,
        &sources,
    )?;
    let snapshot = DurableSnapshot::open(
        sandbox.path(),
        populated_store::policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?;
    Ok(PopulatedDurable {
        snapshot,
        stored: identified(contents.stored())?,
        absent: identified(contents.absent())?,
        _sandbox: sandbox,
    })
}

fn identified(contents: &[GeneratedContent]) -> Result<Vec<ContentIdentity>, Box<dyn Error>> {
    contents
        .iter()
        .map(|content| {
            let identity = populated_store::identify(content.bytes())?;
            Ok(ContentIdentity {
                target: identity.target,
                layout_id: identity.record.id(),
            })
        })
        .collect()
}

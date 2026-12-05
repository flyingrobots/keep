//! This module owns the scene the named read examples are written over: the
//! identities and source bytes picked out of one generated content set.

use std::error::Error;

use super::content_set::ContentSet;
use super::subjects::ContentIdentity;

/// The identities and bytes the examples are written over.
pub(super) struct Scene<'source> {
    /// The stored empty blob.
    pub(super) empty: ContentIdentity,
    /// The stored multi-chunk blob.
    pub(super) multi: ContentIdentity,
    /// The multi-chunk blob's source bytes.
    pub(super) source: &'source [u8],
    /// Its first interior chunk boundary.
    pub(super) boundary: u64,
    /// A blob never stored that shares all but its last chunk with it.
    pub(super) absent: ContentIdentity,
}

impl<'source> Scene<'source> {
    /// Picks the empty, the multi-chunk and the absent sibling content out
    /// of `contents`, under the identities the reference store named.
    ///
    /// # Errors
    ///
    /// Returns an error when the content set lacks one of the three.
    pub(super) fn of(
        contents: &'source ContentSet,
        stored: &[ContentIdentity],
        absent: &[ContentIdentity],
    ) -> Result<Self, Box<dyn Error>> {
        let held = |name| {
            contents
                .stored()
                .iter()
                .position(|content| content.name() == name)
        };
        let multi = held("multi-chunk").ok_or("no multi-chunk content")?;
        let content = contents
            .stored()
            .get(multi)
            .ok_or("no multi-chunk content")?;
        let sibling = contents
            .absent()
            .iter()
            .position(|content| content.name() == "absent-sibling");
        Ok(Self {
            empty: *held("empty")
                .and_then(|index| stored.get(index))
                .ok_or("no empty identity")?,
            multi: *stored.get(multi).ok_or("no multi-chunk identity")?,
            source: content.bytes(),
            boundary: *content
                .interior_boundaries()
                .first()
                .ok_or("no chunk boundary")?,
            absent: *sibling
                .and_then(|index| absent.get(index))
                .ok_or("no absent sibling")?,
        })
    }
}

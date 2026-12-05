//! This module owns the identities and coordinates a history is generated
//! over: for every stored and every absent content, the blob and layout
//! identity both adapters agreed on, its length, and its chunk boundaries.

use std::error::Error;
use std::fmt;

use keep::{BlobId, LayoutId};

use super::content_set::{ContentSet, GeneratedContent};

/// The identities one adapter reports for one content.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct ContentIdentity {
    /// The logical blob identity.
    pub(super) target: BlobId,
    /// The canonical layout identity.
    pub(super) layout_id: LayoutId,
}

/// Prints both identities in their canonical text.
impl fmt::Debug for ContentIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} with {}", self.target, self.layout_id)
    }
}

/// One content as a history addresses it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Subject {
    /// The content class name.
    pub(super) name: &'static str,
    /// The identities both adapters agreed on.
    pub(super) identity: ContentIdentity,
    /// The exact logical length.
    pub(super) length: u64,
    /// The exclusive end of every chunk but the last.
    pub(super) interior_boundaries: Vec<u64>,
}

/// Every content a history may address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Subjects {
    /// Contents both adapters hold.
    pub(super) stored: Vec<Subject>,
    /// Real contents neither adapter holds.
    pub(super) absent: Vec<Subject>,
}

impl Subjects {
    /// Pairs each content with its agreed identities.
    ///
    /// # Errors
    ///
    /// Returns an error when an identity list does not match its contents.
    pub(super) fn new(
        contents: &ContentSet,
        stored: &[ContentIdentity],
        absent: &[ContentIdentity],
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            stored: paired(contents.stored(), stored)?,
            absent: paired(contents.absent(), absent)?,
        })
    }
}

fn paired(
    contents: &[GeneratedContent],
    identities: &[ContentIdentity],
) -> Result<Vec<Subject>, Box<dyn Error>> {
    if contents.len() != identities.len() {
        return Err("identity count differs from content count".into());
    }
    contents
        .iter()
        .zip(identities)
        .map(|(content, identity)| {
            Ok(Subject {
                name: content.name(),
                identity: *identity,
                length: content.length()?,
                interior_boundaries: content.interior_boundaries().to_vec(),
            })
        })
        .collect()
}

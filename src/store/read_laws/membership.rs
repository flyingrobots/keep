//! This module owns the membership answer a read law requires of a view.

use std::fmt;

use super::{ReadLaw, ReadLawObservation, ReadLawViolation};
use crate::BlobId;
use crate::store::ContentReads;

/// What a view says about one blob's membership.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Membership {
    /// The view can serve the blob.
    Present,
    /// The view cannot serve the blob.
    Absent,
}

impl fmt::Display for Membership {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Present => "present",
            Self::Absent => "absent",
        })
    }
}

/// Requires `view` to answer the membership question for `target` with
/// `expected`.
#[allow(
    dead_code,
    reason = "the laws are stubs in this commit; the next one calls this"
)]
pub(super) fn require_membership<C: ContentReads>(
    view: &C,
    law: ReadLaw,
    target: BlobId,
    expected: Membership,
) -> Result<(), ReadLawViolation<C>> {
    let observed = match view.contains_blob(target) {
        Ok(true) => Membership::Present,
        Ok(false) => Membership::Absent,
        Err(source) => {
            let observation = ReadLawObservation::MembershipUnanswered { target, source };
            return Err(ReadLawViolation::new(law, observation));
        }
    };
    if observed == expected {
        return Ok(());
    }
    let observation = ReadLawObservation::MembershipMismatch {
        target,
        expected,
        observed,
    };
    Err(ReadLawViolation::new(law, observation))
}

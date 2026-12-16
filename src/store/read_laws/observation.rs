//! This module owns what a read law observed when it broke: the expected
//! state, the observed state, and the adapter's own evidence.

use std::error::Error;
use std::fmt;

use super::{ContentDifference, Membership, ReadLawFixtureDefect, RefusalProbe};
use crate::store::ContentReads;
use crate::{BlobId, ByteRange};

/// Which reconstruction entry point of the port a law called.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ReconstructionEntry {
    /// `ContentReads::reconstruct`: the view's deterministic layout choice.
    Automatic,
    /// `ContentReads::reconstruct_layout`: the exact committed layout.
    ExactLayout,
}

/// The observation that broke a read law.
///
/// Every variant states what the law expected in its documentation and
/// carries what the adapter did instead. Adapter errors and receipts are
/// carried verbatim as the adapter's own types, so the caller can inspect
/// them; what they hold is the adapter's choice. The suite itself adds no
/// stored bytes to any variant.
///
/// `Debug` prints every field, including identities and whatever the
/// adapter's receipts and errors print. `Display` prints neither identities
/// nor receipts nor adapter errors.
///
/// The enum and each of its struct variants are `#[non_exhaustive]`: the
/// read family can gain variants and fields without a breaking change, so
/// match with `..` and keep a wildcard arm.
#[non_exhaustive]
pub enum ReadLawObservation<C: ContentReads> {
    /// The caller's fixture cannot test the law; the adapter was not judged.
    FixtureDefect(ReadLawFixtureDefect),
    /// Expected a membership answer; the adapter failed to give one.
    #[non_exhaustive]
    MembershipUnanswered {
        /// The blob the law asked about.
        target: BlobId,
        /// The adapter's failure.
        source: C::ContainsError,
    },
    /// The adapter answered the membership question with the wrong answer.
    #[non_exhaustive]
    MembershipMismatch {
        /// The blob the law asked about.
        target: BlobId,
        /// The answer the fixture requires.
        expected: Membership,
        /// The answer the adapter gave.
        observed: Membership,
    },
    /// Expected a receipt for a present blob; the adapter refused.
    #[non_exhaustive]
    ReconstructionRefused {
        /// The entry point that refused.
        entry: ReconstructionEntry,
        /// The adapter's refusal.
        source: C::ReconstructionError,
    },
    /// Expected exactly the fixture's bytes; the adapter emitted others.
    #[non_exhaustive]
    ReconstructedContentMismatch {
        /// The entry point that emitted the bytes.
        entry: ReconstructionEntry,
        /// Where the emitted bytes disagree.
        difference: ContentDifference,
    },
    /// Expected both entry points to return equal receipts for one layout.
    #[non_exhaustive]
    ReceiptMismatch {
        /// The receipt of `ContentReads::reconstruct`.
        automatic: C::ReconstructionReceipt,
        /// The receipt of `ContentReads::reconstruct_layout`.
        exact_layout: C::ReconstructionReceipt,
    },
    /// Expected a receipt for a range inside the blob; the adapter refused.
    #[non_exhaustive]
    RangeRefused {
        /// The range the law asked for.
        requested: ByteRange,
        /// The adapter's refusal.
        source: C::RangeError,
    },
    /// Expected exactly the requested slice; the adapter emitted other bytes.
    #[non_exhaustive]
    RangeContentMismatch {
        /// The range the law asked for.
        requested: ByteRange,
        /// Where the emitted bytes disagree with the slice.
        difference: ContentDifference,
    },
    /// Expected a refusal of a range past the end; the adapter served it.
    #[non_exhaustive]
    PastEndRangeServed {
        /// The one-byte range starting at the end of the blob.
        requested: ByteRange,
        /// The receipt the adapter returned.
        receipt: C::RangeReceipt,
    },
    /// Expected the past-the-end refusal the oracle recognises; the adapter
    /// refused with another error.
    #[non_exhaustive]
    PastEndRefusalUnrecognized {
        /// The one-byte range starting at the end of the blob.
        requested: ByteRange,
        /// The adapter's refusal.
        source: C::RangeError,
    },
    /// Expected a refusal of an absent blob; the adapter served it.
    #[non_exhaustive]
    AbsentBlobServed {
        /// The absent blob the law asked for.
        target: BlobId,
        /// The receipt the adapter returned.
        receipt: C::ReconstructionReceipt,
    },
    /// Expected the absence refusal the oracle recognises; the adapter
    /// refused with another error.
    #[non_exhaustive]
    AbsenceRefusalUnrecognized {
        /// The absent blob the law asked for.
        target: BlobId,
        /// The adapter's refusal.
        source: C::ReconstructionError,
    },
    /// Expected a refusal to write nothing; the adapter had emitted bytes
    /// before it returned the recognised refusal.
    #[non_exhaustive]
    RefusalEmittedBytes {
        /// The refused read that wrote the bytes.
        probe: RefusalProbe,
        /// How many bytes reached the output before the refusal.
        emitted: usize,
    },
}

impl<C: ContentReads> ReadLawObservation<C> {
    /// The adapter error this observation carries, when it carries one.
    pub(super) fn adapter_error(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::MembershipUnanswered { source, .. } => Some(source),
            Self::ReconstructionRefused { source, .. }
            | Self::AbsenceRefusalUnrecognized { source, .. } => Some(source),
            Self::RangeRefused { source, .. } | Self::PastEndRefusalUnrecognized { source, .. } => {
                Some(source)
            }
            Self::FixtureDefect(_)
            | Self::MembershipMismatch { .. }
            | Self::ReconstructedContentMismatch { .. }
            | Self::ReceiptMismatch { .. }
            | Self::RangeContentMismatch { .. }
            | Self::PastEndRangeServed { .. }
            | Self::AbsentBlobServed { .. }
            | Self::RefusalEmittedBytes { .. } => None,
        }
    }
}

/// One named field of a variant, as `Debug` prints it.
type DebugField<'field> = (&'field str, &'field dyn fmt::Debug);

impl<C: ContentReads> fmt::Debug for ReadLawObservation<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, fields): (&str, &[DebugField<'_>]) = match self {
            Self::FixtureDefect(defect) => ("FixtureDefect", &[("defect", defect)]),
            Self::MembershipUnanswered { target, source } => (
                "MembershipUnanswered",
                &[("target", target), ("source", source)],
            ),
            Self::MembershipMismatch {
                target,
                expected,
                observed,
            } => (
                "MembershipMismatch",
                &[
                    ("target", target),
                    ("expected", expected),
                    ("observed", observed),
                ],
            ),
            Self::ReconstructionRefused { entry, source } => (
                "ReconstructionRefused",
                &[("entry", entry), ("source", source)],
            ),
            Self::ReconstructedContentMismatch { entry, difference } => (
                "ReconstructedContentMismatch",
                &[("entry", entry), ("difference", difference)],
            ),
            Self::ReceiptMismatch {
                automatic,
                exact_layout,
            } => (
                "ReceiptMismatch",
                &[("automatic", automatic), ("exact_layout", exact_layout)],
            ),
            Self::RangeRefused { requested, source } => (
                "RangeRefused",
                &[("requested", requested), ("source", source)],
            ),
            Self::RangeContentMismatch {
                requested,
                difference,
            } => (
                "RangeContentMismatch",
                &[("requested", requested), ("difference", difference)],
            ),
            Self::PastEndRangeServed { requested, receipt } => (
                "PastEndRangeServed",
                &[("requested", requested), ("receipt", receipt)],
            ),
            Self::PastEndRefusalUnrecognized { requested, source } => (
                "PastEndRefusalUnrecognized",
                &[("requested", requested), ("source", source)],
            ),
            Self::AbsentBlobServed { target, receipt } => (
                "AbsentBlobServed",
                &[("target", target), ("receipt", receipt)],
            ),
            Self::AbsenceRefusalUnrecognized { target, source } => (
                "AbsenceRefusalUnrecognized",
                &[("target", target), ("source", source)],
            ),
            Self::RefusalEmittedBytes { probe, emitted } => (
                "RefusalEmittedBytes",
                &[("probe", probe), ("emitted", emitted)],
            ),
        };
        let mut structure = formatter.debug_struct(name);
        for (field, value) in fields {
            structure.field(field, value);
        }
        structure.finish()
    }
}

impl fmt::Display for ReconstructionEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Automatic => "reconstruct",
            Self::ExactLayout => "reconstruct_layout",
        })
    }
}

//! This module owns what a read law observed when it broke: the expected
//! state, the observed state, and the adapter's own evidence.

use std::error::Error;
use std::fmt;

use super::{ContentDifference, Membership, ReadLawFixtureDefect};
use crate::store::ContentReads;
use crate::{BlobId, ByteRange};

/// Which reconstruction entry point of the port a law called.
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
/// carried as the adapter's own types, never as text, so the caller can
/// inspect them. No variant carries stored content.
#[non_exhaustive]
pub enum ReadLawObservation<C: ContentReads> {
    /// The caller's fixture cannot test the law; the adapter was not judged.
    FixtureDefect(ReadLawFixtureDefect),
    /// Expected a membership answer; the adapter failed to give one.
    MembershipUnanswered {
        /// The blob the law asked about.
        target: BlobId,
        /// The adapter's failure.
        source: C::ContainsError,
    },
    /// The adapter answered the membership question with the wrong answer.
    MembershipMismatch {
        /// The blob the law asked about.
        target: BlobId,
        /// The answer the fixture requires.
        expected: Membership,
        /// The answer the adapter gave.
        observed: Membership,
    },
    /// Expected a receipt for a present blob; the adapter refused.
    ReconstructionRefused {
        /// The entry point that refused.
        entry: ReconstructionEntry,
        /// The adapter's refusal.
        source: C::ReconstructionError,
    },
    /// Expected exactly the fixture's bytes; the adapter emitted others.
    ReconstructedContentMismatch {
        /// The entry point that emitted the bytes.
        entry: ReconstructionEntry,
        /// Where the emitted bytes disagree.
        difference: ContentDifference,
    },
    /// Expected both entry points to return equal receipts for one layout.
    ReceiptMismatch {
        /// The receipt of `ContentReads::reconstruct`.
        automatic: C::ReconstructionReceipt,
        /// The receipt of `ContentReads::reconstruct_layout`.
        exact_layout: C::ReconstructionReceipt,
    },
    /// Expected a receipt for a range inside the blob; the adapter refused.
    RangeRefused {
        /// The range the law asked for.
        requested: ByteRange,
        /// The adapter's refusal.
        source: C::RangeError,
    },
    /// Expected exactly the requested slice; the adapter emitted other bytes.
    RangeContentMismatch {
        /// The range the law asked for.
        requested: ByteRange,
        /// Where the emitted bytes disagree with the slice.
        difference: ContentDifference,
    },
    /// Expected a refusal of a range past the end; the adapter served it.
    PastEndRangeServed {
        /// The one-byte range starting at the end of the blob.
        requested: ByteRange,
        /// The receipt the adapter returned.
        receipt: C::RangeReceipt,
    },
    /// Expected the past-the-end refusal the oracle recognises; the adapter
    /// refused with another error.
    PastEndRefusalUnrecognized {
        /// The one-byte range starting at the end of the blob.
        requested: ByteRange,
        /// The adapter's refusal.
        source: C::RangeError,
    },
    /// Expected a refusal of an absent blob; the adapter served it.
    AbsentBlobServed {
        /// The absent blob the law asked for.
        target: BlobId,
        /// The receipt the adapter returned.
        receipt: C::ReconstructionReceipt,
    },
    /// Expected the absence refusal the oracle recognises; the adapter
    /// refused with another error.
    AbsenceRefusalUnrecognized {
        /// The absent blob the law asked for.
        target: BlobId,
        /// The adapter's refusal.
        source: C::ReconstructionError,
    },
    /// Expected a refusal to write nothing; the adapter had emitted bytes
    /// before it returned the recognised refusal.
    RefusalEmittedBytes {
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
            Self::RefusalEmittedBytes { emitted } => {
                ("RefusalEmittedBytes", &[("emitted", emitted)])
            }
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

/// States the expected and the observed state; an adapter error is reported
/// through `source()` and is not repeated here.
impl<C: ContentReads> fmt::Display for ReadLawObservation<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FixtureDefect(defect) => write!(formatter, "{defect}"),
            Self::MembershipUnanswered { .. } => {
                formatter.write_str("expected a membership answer, observed a failure")
            }
            Self::MembershipMismatch {
                expected, observed, ..
            } => write!(
                formatter,
                "expected the blob reported {expected}, observed {observed}"
            ),
            Self::ReconstructionRefused { entry, .. } => {
                write!(
                    formatter,
                    "expected a receipt from {entry}, observed a refusal"
                )
            }
            Self::ReconstructedContentMismatch { entry, difference } => {
                write!(formatter, "{entry} emitted other bytes: {difference}")
            }
            Self::ReceiptMismatch {
                automatic,
                exact_layout,
            } => write!(
                formatter,
                "expected equal receipts, observed {automatic:?} from reconstruct and \
                 {exact_layout:?} from reconstruct_layout"
            ),
            Self::RangeRefused { requested, .. } => {
                write!(
                    formatter,
                    "expected a receipt for {}, observed a refusal",
                    Spelled(*requested)
                )
            }
            Self::RangeContentMismatch {
                requested,
                difference,
            } => write!(
                formatter,
                "{} emitted other bytes: {difference}",
                Spelled(*requested)
            ),
            Self::PastEndRangeServed { requested, receipt } => write!(
                formatter,
                "expected a refusal of {} past the end, observed receipt {receipt:?}",
                Spelled(*requested)
            ),
            Self::PastEndRefusalUnrecognized { requested, .. } => write!(
                formatter,
                "expected the past-the-end refusal of {}, observed another refusal",
                Spelled(*requested)
            ),
            Self::AbsentBlobServed { receipt, .. } => write!(
                formatter,
                "expected a refusal of the absent blob, observed receipt {receipt:?}"
            ),
            Self::AbsenceRefusalUnrecognized { .. } => {
                formatter.write_str("expected the absence refusal, observed another refusal")
            }
            Self::RefusalEmittedBytes { emitted } => write!(
                formatter,
                "expected a refusal with nothing written, observed {emitted} bytes written"
            ),
        }
    }
}

/// A range as a violation message spells it.
struct Spelled(ByteRange);

impl fmt::Display for Spelled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the range at offset {} of length {}",
            self.0.offset(),
            self.0.length()
        )
    }
}

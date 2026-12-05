//! This module owns the message a broken-law observation prints: the
//! expected and the observed state, without identities, receipts, adapter
//! errors or content.

use std::fmt;

use super::{ReadLawObservation, RefusalProbe};
use crate::ByteRange;
use crate::store::ContentReads;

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
            Self::ReceiptMismatch { .. } => formatter.write_str(
                "expected equal receipts from reconstruct and reconstruct_layout, observed \
                 unequal receipts",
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
            Self::PastEndRangeServed { requested, .. } => write!(
                formatter,
                "expected a refusal of {} past the end, observed a receipt",
                Spelled(*requested)
            ),
            Self::PastEndRefusalUnrecognized { requested, .. } => write!(
                formatter,
                "expected the past-the-end refusal of {}, observed another refusal",
                Spelled(*requested)
            ),
            Self::AbsentBlobServed { .. } => {
                formatter.write_str("expected a refusal of the absent blob, observed a receipt")
            }
            Self::AbsenceRefusalUnrecognized { .. } => {
                formatter.write_str("expected the absence refusal, observed another refusal")
            }
            Self::RefusalEmittedBytes { probe, emitted } => write!(
                formatter,
                "expected the refusal of {} to write nothing, observed {emitted} bytes written",
                Probed(*probe)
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

/// A refusal probe as a violation message spells it, without its identity.
struct Probed(RefusalProbe);

impl fmt::Display for Probed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            RefusalProbe::PastEndRange { requested } => Spelled(requested).fmt(formatter),
            RefusalProbe::AbsentBlob { .. } => formatter.write_str("the absent blob"),
        }
    }
}

//! This module owns the message a broken-law observation prints: the
//! expected and the observed state, without identities or content.

use std::fmt;

use super::ReadLawObservation;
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

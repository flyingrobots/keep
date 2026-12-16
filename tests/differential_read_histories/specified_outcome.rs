//! This module owns what a named read example specifies: the outcome the
//! read contract requires of an operation, written from identities and
//! source bytes, and whether an observation meets it.
//!
//! A specification is checked field by field against an observation; it is
//! never produced by running an adapter. Every specified output is unflushed:
//! both adapters document that a read does not flush the caller's writer.

use keep::ByteRange;

use super::observation::{Observation, Refusal};
use super::observed_output::ObservedOutput;
use super::read_operation::ReadOperation;
use super::subjects::ContentIdentity;

/// What the contract requires an operation to show.
pub(super) enum Specified<'source> {
    /// This membership answer.
    Membership(bool),
    /// A receipt naming these identities and exactly these bytes.
    Reconstructed(ContentIdentity, &'source [u8]),
    /// A receipt naming these identities and this range, and exactly these bytes.
    RangeRead(ContentIdentity, ByteRange, &'source [u8]),
    /// This refusal, after the output accepted exactly these bytes.
    Refused(Refusal, &'source [u8]),
}

impl Specified<'_> {
    pub(super) fn is_met_by(&self, observed: &Observation) -> bool {
        match (self, observed) {
            (Self::Membership(expected), Observation::Membership(answer)) => expected == answer,
            (
                Self::Reconstructed(identity, bytes),
                Observation::Reconstructed { evidence, output },
            ) => {
                evidence.target() == identity.target
                    && evidence.layout_id() == identity.layout_id
                    && u64::try_from(bytes.len())
                        .is_ok_and(|length| evidence.bytes_written().get() == length)
                    && holds(output, bytes)
            }
            (
                Self::RangeRead(identity, requested, bytes),
                Observation::RangeRead { evidence, output },
            ) => {
                evidence.target() == identity.target
                    && evidence.layout_id() == identity.layout_id
                    && evidence.requested() == *requested
                    && evidence.bytes_written() == requested.length()
                    && holds(output, bytes)
            }
            (Self::Refused(expected, accepted), Observation::Refused { refusal, output }) => {
                expected == refusal && holds(output, accepted)
            }
            _ => false,
        }
    }
}

/// One named example.
pub(super) struct Example<'source> {
    /// The promise, as a sentence.
    pub(super) name: &'static str,
    /// The operation applied.
    pub(super) operation: ReadOperation,
    /// What it must show.
    pub(super) specified: Specified<'source>,
}

impl<'source> Example<'source> {
    /// Names what `operation` must show.
    pub(super) const fn new(
        name: &'static str,
        operation: ReadOperation,
        specified: Specified<'source>,
    ) -> Self {
        Self {
            name,
            operation,
            specified,
        }
    }
}

/// Whether the output accepted exactly `bytes` and was never flushed.
fn holds(output: &ObservedOutput, bytes: &[u8]) -> bool {
    output.as_slice() == bytes && output.flushes() == 0
}

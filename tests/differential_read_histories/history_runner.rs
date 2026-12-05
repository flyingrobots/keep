//! This module owns applying a history to two read views and finding the
//! first step at which a caller could tell them apart.
//!
//! One generic function drives both adapters through `ContentReads`, so the
//! history takes one code path whichever adapter answers. The two views are
//! stepped together and each step's observations are dropped once compared:
//! memory is bounded by two outputs of one operation, not by the history.
//! Neither view is the oracle; a divergence names both observations.

use std::error::Error;
use std::fmt;

use super::accepted_bytes::AcceptedBytes;
use super::observation::{Observation, OutcomeClass, Refusal};
use super::observed_reads::ObservedReads;
use super::output_sink::{OutputSink, SinkWriter};
use super::read_operation::ReadOperation;

/// Applies one operation to one view and reports what the caller saw.
pub(super) fn observe<R: ObservedReads>(view: &R, operation: ReadOperation) -> Observation {
    match operation {
        ReadOperation::ContainsBlob { target } => match view.contains_blob(target) {
            Ok(answer) => Observation::Membership(answer),
            Err(error) => unclassified(&error, Vec::new()),
        },
        ReadOperation::Reconstruct { target, sink } => {
            reconstruction::<R>(sink, |output| view.reconstruct(target, output))
        }
        ReadOperation::ReconstructLayout { layout_id, sink } => {
            reconstruction::<R>(sink, |output| view.reconstruct_layout(layout_id, output))
        }
        ReadOperation::ReadRange {
            target,
            requested,
            sink,
        } => range::<R>(sink, |output| view.read_range(target, requested, output)),
        ReadOperation::ReadLayoutRange {
            layout_id,
            requested,
            sink,
        } => range::<R>(sink, |output| {
            view.read_layout_range(layout_id, requested, output)
        }),
    }
}

fn reconstruction<R: ObservedReads>(
    sink: OutputSink,
    read: impl FnOnce(&mut SinkWriter) -> Result<R::ReconstructionReceipt, R::ReconstructionError>,
) -> Observation {
    let mut writer = SinkWriter::new(sink);
    let result = read(&mut writer);
    let output = writer.into_accepted();
    match result {
        Ok(receipt) => Observation::Reconstructed {
            evidence: R::reconstruction_evidence(receipt),
            output: AcceptedBytes::new(output),
        },
        Err(error) => refused(R::reconstruction_refusal(&error), &error, output),
    }
}

fn range<R: ObservedReads>(
    sink: OutputSink,
    read: impl FnOnce(&mut SinkWriter) -> Result<R::RangeReceipt, R::RangeError>,
) -> Observation {
    let mut writer = SinkWriter::new(sink);
    let result = read(&mut writer);
    let output = writer.into_accepted();
    match result {
        Ok(receipt) => Observation::RangeRead {
            evidence: R::range_evidence(receipt),
            output: AcceptedBytes::new(output),
        },
        Err(error) => refused(R::range_refusal(&error), &error, output),
    }
}

fn refused(refusal: Option<Refusal>, error: &dyn Error, output: Vec<u8>) -> Observation {
    match refusal {
        Some(refusal) => Observation::Refused {
            refusal,
            output: AcceptedBytes::new(output),
        },
        None => unclassified(error, output),
    }
}

/// Renders an error outside the vocabulary with its whole source chain.
fn unclassified(error: &dyn Error, output: Vec<u8>) -> Observation {
    let mut detail = format!("{error:?}");
    let mut source = error.source();
    while let Some(cause) = source {
        detail = format!("{detail} <- {cause:?}");
        source = cause.source();
    }
    Observation::Unclassified {
        detail,
        output: AcceptedBytes::new(output),
    }
}

/// The first step of a history at which two views are distinguishable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Divergence {
    /// The zero-based index of the step.
    pub(super) index: usize,
    /// The operation applied at that step.
    pub(super) operation: ReadOperation,
    /// What the left view showed.
    pub(super) left: Observation,
    /// What the right view showed.
    pub(super) right: Observation,
}

impl fmt::Display for Divergence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "step {}: {}", self.index, self.operation)?;
        writeln!(formatter, "  left:  {:?}", self.left)?;
        writeln!(formatter, "  right: {:?}", self.right)?;
        match (self.left.output(), self.right.output()) {
            (Some(left), Some(right)) => match left.first_difference(right) {
                Some(offset) => write!(formatter, "  outputs first differ at byte {offset}"),
                None => formatter.write_str("  outputs are byte-identical"),
            },
            _ => formatter.write_str("  the operation writes no output"),
        }
    }
}

/// Whether a caller could tell the two observations apart, or either is
/// outside the shared vocabulary.
fn distinguishable(left: &Observation, right: &Observation) -> bool {
    left != right
        || left.outcome() == OutcomeClass::Unclassified
        || right.outcome() == OutcomeClass::Unclassified
}

/// Steps both views through `history` together.
///
/// # Errors
///
/// Returns the first divergent step; otherwise the outcome class the two
/// views agreed on at every step, in order.
pub(super) fn agreed_outcomes<L, R>(
    history: &[ReadOperation],
    left: &L,
    right: &R,
) -> Result<Vec<OutcomeClass>, Box<Divergence>>
where
    L: ObservedReads,
    R: ObservedReads,
{
    let mut outcomes = Vec::with_capacity(history.len());
    for (index, operation) in history.iter().copied().enumerate() {
        let observed_left = observe(left, operation);
        let observed_right = observe(right, operation);
        if distinguishable(&observed_left, &observed_right) {
            return Err(Box::new(Divergence {
                index,
                operation,
                left: observed_left,
                right: observed_right,
            }));
        }
        outcomes.push(observed_left.outcome());
    }
    Ok(outcomes)
}

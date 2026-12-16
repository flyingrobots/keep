//! This module owns the catalogue of named read examples: each a read
//! operation over one generated content set, with the outcome the read
//! contract requires written from identities and source bytes.
//!
//! A reduced counterexample found by the generated law is added here as a
//! named example, with the outcome the contract requires.

use std::error::Error;

use keep::{BlobId, ByteLength, ByteOffset, ByteRange, LayoutId};

use super::near_miss_identity::{NearMiss, near_miss};
use super::observation::Refusal;
use super::output_sink::{OutputSink, SINK_FAILURE_KIND};
use super::read_operation::ReadOperation;
use super::specified_outcome::{Example, Specified};
use super::specified_scene::Scene;

fn range(offset: u64, length: u64) -> Result<ByteRange, Box<dyn Error>> {
    Ok(ByteRange::new(
        ByteOffset::new(offset),
        ByteLength::new(length),
    )?)
}

fn slice(source: &[u8], requested: ByteRange) -> Result<&[u8], Box<dyn Error>> {
    Ok(source
        .get(usize::try_from(requested.offset().get())?..usize::try_from(requested.end().get())?)
        .ok_or("the example range lies outside its source")?)
}

/// Every named example over `scene`.
///
/// # Errors
///
/// Returns an error when an example's coordinates cannot be formed.
pub(super) fn examples<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let mut examples = whole_reads(scene)?;
    examples.extend(range_reads(scene)?);
    examples.extend(unflushed_reads(scene)?);
    examples.extend(range_refusals(scene)?);
    examples.extend(near_miss_refusals(scene)?);
    examples.extend(absent_refusals(scene)?);
    examples.extend(output_refusals(scene)?);
    Ok(examples)
}

type Examples<'source> = Result<Vec<Example<'source>>, Box<dyn Error>>;

const UNBOUNDED: OutputSink = OutputSink::Unbounded;

fn whole_reads<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let target = scene.multi.target;
    let exact_budget = OutputSink::StallsAfter(u64::try_from(scene.source.len())?);
    Ok(vec![
        Example::new(
            "a stored blob is present",
            ReadOperation::ContainsBlob { target },
            Specified::Membership(true),
        ),
        Example::new(
            "a multi-chunk blob reconstructs to its source",
            ReadOperation::Reconstruct {
                target,
                sink: UNBOUNDED,
            },
            Specified::Reconstructed(scene.multi, scene.source),
        ),
        Example::new(
            "the empty blob reconstructs by layout to no bytes",
            ReadOperation::ReconstructLayout {
                layout_id: scene.empty.layout_id,
                sink: UNBOUNDED,
            },
            Specified::Reconstructed(scene.empty, &[]),
        ),
        Example::new(
            "a sink budget of exactly the output succeeds",
            ReadOperation::Reconstruct {
                target,
                sink: exact_budget,
            },
            Specified::Reconstructed(scene.multi, scene.source),
        ),
    ])
}

fn range_reads<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let (target, layout_id) = (scene.multi.target, scene.multi.layout_id);
    let straddling = range(scene.boundary.saturating_sub(1), 2)?;
    let at_end = range(u64::try_from(scene.source.len())?, 0)?;
    let crossing = slice(scene.source, straddling)?;
    Ok(vec![
        Example::new(
            "a range across a chunk boundary is its source slice",
            ReadOperation::ReadRange {
                target,
                requested: straddling,
                sink: UNBOUNDED,
            },
            Specified::RangeRead(scene.multi, straddling, crossing),
        ),
        Example::new(
            "an empty range at the end is read as no bytes",
            ReadOperation::ReadLayoutRange {
                layout_id,
                requested: at_end,
                sink: UNBOUNDED,
            },
            Specified::RangeRead(scene.multi, at_end, &[]),
        ),
    ])
}

/// Both adapters document that a read does not flush the caller's writer.
fn unflushed_reads<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let (target, layout_id) = (scene.multi.target, scene.multi.layout_id);
    let requested = range(scene.boundary.saturating_sub(1), 2)?;
    let sink = OutputSink::FailsFlush;
    Ok(vec![
        Example::new(
            "a reconstruction never flushes, so an output that fails every flush succeeds",
            ReadOperation::Reconstruct { target, sink },
            Specified::Reconstructed(scene.multi, scene.source),
        ),
        Example::new(
            "a range read never flushes, so an output that fails every flush succeeds",
            ReadOperation::ReadLayoutRange {
                layout_id,
                requested,
                sink,
            },
            Specified::RangeRead(scene.multi, requested, slice(scene.source, requested)?),
        ),
    ])
}

fn range_refusals<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let target = scene.multi.target;
    let length = u64::try_from(scene.source.len())?;
    let target_length = target.logical_length();
    let beyond = |name, requested| {
        Example::new(
            name,
            ReadOperation::ReadRange {
                target,
                requested,
                sink: UNBOUNDED,
            },
            Specified::Refused(
                Refusal::RangeOutOfBounds {
                    requested,
                    target_length,
                },
                &[],
            ),
        )
    };
    Ok(vec![
        beyond(
            "an empty range one past the end is out of bounds",
            range(length.saturating_add(1), 0)?,
        ),
        beyond(
            "a range ending one past the end is out of bounds",
            range(length.saturating_sub(1), 2)?,
        ),
        beyond(
            "a range at the largest coordinate is out of bounds",
            range(u64::MAX.saturating_sub(1), 1)?,
        ),
    ])
}

fn near_miss_refusals<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let longer: BlobId = near_miss(&scene.multi.target, NearMiss::LongerBy(1))?;
    let other: LayoutId = near_miss(&scene.multi.layout_id, NearMiss::DigestDigit(63))?;
    let requested = range(0, u64::try_from(scene.source.len())?)?;
    Ok(vec![
        Example::new(
            "a stored digest claiming one more byte is not present",
            ReadOperation::ContainsBlob { target: longer },
            Specified::Membership(false),
        ),
        Example::new(
            "a stored digest claiming one more byte is refused as absent",
            ReadOperation::Reconstruct {
                target: longer,
                sink: UNBOUNDED,
            },
            Specified::Refused(Refusal::BlobAbsent { requested: longer }, &[]),
        ),
        Example::new(
            "a layout one digit from a stored one is refused as absent",
            ReadOperation::ReadLayoutRange {
                layout_id: other,
                requested,
                sink: UNBOUNDED,
            },
            Specified::Refused(Refusal::LayoutAbsent { requested: other }, &[]),
        ),
    ])
}

fn absent_refusals<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let (sibling, sibling_layout) = (scene.absent.target, scene.absent.layout_id);
    let requested = range(0, u64::try_from(scene.source.len())?)?;
    Ok(vec![
        Example::new(
            "a blob sharing all but its last chunk with a stored one is refused as absent",
            ReadOperation::ReadRange {
                target: sibling,
                requested,
                sink: UNBOUNDED,
            },
            Specified::Refused(Refusal::BlobAbsent { requested: sibling }, &[]),
        ),
        Example::new(
            "the layout of a blob never stored is refused as absent",
            ReadOperation::ReconstructLayout {
                layout_id: sibling_layout,
                sink: UNBOUNDED,
            },
            Specified::Refused(
                Refusal::LayoutAbsent {
                    requested: sibling_layout,
                },
                &[],
            ),
        ),
    ])
}

fn output_refusals<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let (target, layout) = (scene.multi.target, scene.multi.layout_id);
    let requested = range(scene.boundary.saturating_sub(1), 3)?;
    let stalled = Refusal::OutputStalled {
        layout,
        bytes_written: 5,
    };
    let failed = Refusal::OutputFailed {
        layout,
        bytes_written: 2,
        kind: SINK_FAILURE_KIND,
    };
    Ok(vec![
        Example::new(
            "a stalled output keeps its accepted prefix of a reconstruction",
            ReadOperation::Reconstruct {
                target,
                sink: OutputSink::StallsAfter(5),
            },
            Specified::Refused(stalled, slice(scene.source, range(0, 5)?)?),
        ),
        Example::new(
            "a failed output keeps its accepted prefix of a range",
            ReadOperation::ReadRange {
                target,
                requested,
                sink: OutputSink::FailsAfter(2),
            },
            Specified::Refused(
                failed,
                slice(scene.source, range(requested.offset().get(), 2)?)?,
            ),
        ),
    ])
}

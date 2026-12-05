//! Named read examples whose outcome is written down from the read contract
//! and the generated source bytes, required of both adapters.
//!
//! Subject: product behaviour of both adapters at the `ContentReads` port.
//! Size: medium; one durable store in an owned scratch directory.
//! Oracle: specified, class 1: the source bytes and the port's stated laws
//! (exact bytes, exact layout, exact range, absence refused with nothing
//! written, a failed output keeps its accepted prefix). The generated law
//! only shows the adapters agree; these examples show what they agree on.
//!
//! A reduced counterexample found by the generated law is added here as a
//! named example, with the outcome the contract requires.

use std::error::Error;

use keep::{BlobId, ByteLength, ByteOffset, ByteRange, LayoutId};

use super::content_set::ContentSet;
use super::durable_population;
use super::history_runner::observe;
use super::near_miss_identity::{NearMiss, near_miss};
use super::observation::Refusal;
use super::observed_reads::ObservedReads;
use super::output_sink::{OutputSink, SINK_FAILURE_KIND};
use super::read_operation::ReadOperation;
use super::recorded_seeds::FIRST_SEED;
use super::reference_population;
use super::specified_outcome::{Example, Specified};
use super::subjects::ContentIdentity;

type TestResult = Result<(), Box<dyn Error>>;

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

/// The identities and bytes the examples are written over.
struct Scene<'source> {
    empty: ContentIdentity,
    multi: ContentIdentity,
    source: &'source [u8],
    boundary: u64,
    absent: ContentIdentity,
}

type Examples<'source> = Result<Vec<Example<'source>>, Box<dyn Error>>;

const UNBOUNDED: OutputSink = OutputSink::Unbounded;

fn exact_reads<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let (target, layout_id) = (scene.multi.target, scene.multi.layout_id);
    let length = u64::try_from(scene.source.len())?;
    let straddling = range(scene.boundary.saturating_sub(1), 2)?;
    let at_end = range(length, 0)?;
    let exact_budget = OutputSink::StallsAfter(length);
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
            "a range across a chunk boundary is its source slice",
            ReadOperation::ReadRange {
                target,
                requested: straddling,
                sink: UNBOUNDED,
            },
            Specified::RangeRead(scene.multi, straddling, slice(scene.source, straddling)?),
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

fn absences<'source>(scene: &Scene<'source>) -> Examples<'source> {
    let longer: BlobId = near_miss(&scene.multi.target, NearMiss::LengthPlusOne)?;
    let other: LayoutId = near_miss(&scene.multi.layout_id, NearMiss::DigestDigit(63))?;
    let (sibling, sibling_layout) = (scene.absent.target, scene.absent.layout_id);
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

/// Requires `view` to show what each example specifies.
fn require_examples<R: ObservedReads>(adapter: &str, view: &R, examples: &[Example<'_>]) {
    for example in examples {
        let observed = observe(view, example.operation);
        assert!(
            example.specified.is_met_by(&observed),
            "the {adapter} adapter does not meet `{}` ({}): {observed:?}",
            example.name,
            example.operation
        );
    }
}

#[test]
fn both_adapters_meet_every_specified_read_example() -> TestResult {
    let contents = ContentSet::generate(FIRST_SEED)?;
    let reference = reference_population::populate(&contents)?;
    let durable = durable_population::populate("differential-specified-examples", &contents)?;
    let position = |name| {
        contents
            .stored()
            .iter()
            .position(|content| content.name() == name)
    };
    let multi_index = position("multi-chunk").ok_or("no multi-chunk content")?;
    let multi_content = contents
        .stored()
        .get(multi_index)
        .ok_or("no multi-chunk content")?;
    let sibling = contents
        .absent()
        .iter()
        .position(|content| content.name() == "absent-sibling");
    let scene = Scene {
        empty: *position("empty")
            .and_then(|index| reference.stored.get(index))
            .ok_or("no empty identity")?,
        multi: *reference
            .stored
            .get(multi_index)
            .ok_or("no multi-chunk identity")?,
        source: multi_content.bytes(),
        boundary: *multi_content
            .interior_boundaries()
            .first()
            .ok_or("no chunk boundary")?,
        absent: *sibling
            .and_then(|index| reference.absent.get(index))
            .ok_or("no absent sibling")?,
    };
    let mut examples = exact_reads(&scene)?;
    examples.extend(range_refusals(&scene)?);
    examples.extend(absences(&scene)?);
    examples.extend(output_refusals(&scene)?);
    assert_eq!(examples.len(), 16, "every named example is required");
    require_examples("reference", &reference.store, &examples);
    require_examples("durable", &durable.snapshot, &examples);
    Ok(())
}

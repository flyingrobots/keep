//! This module owns turning a seed into a read history over a set of
//! subjects.
//!
//! The history holds the enumerated identity steps, every class combination
//! once, and further combinations that complete a read of stored bytes, and
//! is shuffled, so no class is absent and no
//! class order is baked in. Every coordinate inside a class (which content,
//! which offset and length, which digest digit, which sink budget) is drawn
//! from the seeded stream. Generation consults nothing but the seed and the
//! subjects.

use std::error::Error;

use keep::{BlobId, ByteRange, LayoutId};

use super::identity_enumeration::enumerated;
use super::near_miss_identity::{
    BLOB_LENGTH_STEP, DIGEST_DIGITS, LAYOUT_LENGTH_STEP, NearMiss, near_miss,
};
use super::output_sink::OutputSink;
use super::range_draw::{drawn_range, realizes};
use super::read_operation::ReadOperation;
use super::seeded_stream::SeededStream;
use super::step_shape::{IdentityClass, OperationKind, RangeClass, SinkClass, StepShape};
use super::subjects::{ContentIdentity, Subject, Subjects};

/// The largest budget of a sink on an operation that emits nothing.
const IDLE_BUDGET_BYTES: u64 = 1024;

/// One generated step: its classes and the operation drawn from them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GeneratedStep {
    /// The classes the operation was drawn from.
    pub(super) shape: StepShape,
    /// The operation.
    pub(super) operation: ReadOperation,
}

/// Generates the `length`-step history `seed` names over `subjects`.
///
/// # Errors
///
/// Returns an error when `length` cannot hold the enumerated steps and every
/// class combination, or when no subject can realize a class.
pub(super) fn generate(
    seed: u64,
    subjects: &Subjects,
    length: usize,
) -> Result<Vec<GeneratedStep>, Box<dyn Error>> {
    let mut stream = SeededStream::new(seed);
    let mut steps = enumerated(subjects)?;
    let mut shapes = StepShape::every();
    let fixed = steps.len().saturating_add(shapes.len());
    let productive = shapes
        .iter()
        .copied()
        .filter(|shape| reads_stored_bytes(*shape))
        .collect::<Vec<_>>();
    for _ in fixed..length {
        let again = *productive
            .get(stream.index(productive.len()))
            .ok_or("no productive shape to repeat")?;
        shapes.push(again);
    }
    for shape in shapes {
        steps.push(GeneratedStep {
            shape,
            operation: operation(&mut stream, subjects, shape)?,
        });
    }
    if steps.len() != length {
        return Err("the history is too short for its enumerated steps and combinations".into());
    }
    shuffle(&mut stream, &mut steps);
    Ok(steps)
}

/// Whether a step of this shape completes a read of at least one stored
/// byte: the remainder of a history is drawn from these, so most steps
/// compare real content instead of repeating a refusal.
fn reads_stored_bytes(shape: StepShape) -> bool {
    let nonempty = matches!(
        shape.range,
        None | Some(
            RangeClass::Interior
                | RangeClass::ChunkStraddling
                | RangeClass::Suffix
                | RangeClass::Whole
        )
    );
    let completes = matches!(
        shape.sink,
        Some(SinkClass::Unbounded | SinkClass::FailsFlush)
    );
    shape.identity == IdentityClass::Stored && nonempty && completes
}

/// The operations of a generated history, in order.
pub(super) fn operations(steps: &[GeneratedStep]) -> Vec<ReadOperation> {
    steps.iter().map(|step| step.operation).collect()
}

fn shuffle(stream: &mut SeededStream, steps: &mut [GeneratedStep]) {
    for last in (1..steps.len()).rev() {
        steps.swap(last, stream.index(last.saturating_add(1)));
    }
}

fn operation(
    stream: &mut SeededStream,
    subjects: &Subjects,
    shape: StepShape,
) -> Result<ReadOperation, Box<dyn Error>> {
    let subject = drawn_subject(stream, subjects, shape)?;
    let requested = shape
        .range
        .map(|class| drawn_range(stream, subject, class))
        .transpose()?;
    let emitted = requested.map_or(subject.length, |range| range.length().get());
    let sink = shape.sink.map_or(OutputSink::Unbounded, |class| {
        drawn_sink(stream, class, emitted)
    });
    let named = ContentIdentity {
        target: blob_identity(stream, subject, shape.identity)?,
        layout_id: layout_identity(stream, subject, shape.identity)?,
    };
    call(shape.kind, named, requested, sink)
}

/// The call of `kind` naming `named`, over `requested`, into `sink`.
///
/// # Errors
///
/// Returns an error when a range method is given no range.
pub(super) fn call(
    kind: OperationKind,
    named: ContentIdentity,
    requested: Option<ByteRange>,
    sink: OutputSink,
) -> Result<ReadOperation, Box<dyn Error>> {
    let (target, layout_id) = (named.target, named.layout_id);
    Ok(match (kind, requested) {
        (OperationKind::ContainsBlob, _) => ReadOperation::ContainsBlob { target },
        (OperationKind::Reconstruct, _) => ReadOperation::Reconstruct { target, sink },
        (OperationKind::ReconstructLayout, _) => {
            ReadOperation::ReconstructLayout { layout_id, sink }
        }
        (OperationKind::ReadRange, Some(requested)) => ReadOperation::ReadRange {
            target,
            requested,
            sink,
        },
        (OperationKind::ReadLayoutRange, Some(requested)) => ReadOperation::ReadLayoutRange {
            layout_id,
            requested,
            sink,
        },
        (OperationKind::ReadRange | OperationKind::ReadLayoutRange, None) => {
            return Err("a range method was given no range".into());
        }
    })
}

/// A subject of the shape's identity class that can realize its range class.
fn drawn_subject<'subjects>(
    stream: &mut SeededStream,
    subjects: &'subjects Subjects,
    shape: StepShape,
) -> Result<&'subjects Subject, Box<dyn Error>> {
    let pool = match shape.identity {
        IdentityClass::Stored | IdentityClass::NearMiss => &subjects.stored,
        IdentityClass::Absent => &subjects.absent,
    };
    let eligible = pool
        .iter()
        .filter(|subject| shape.range.is_none_or(|class| realizes(subject, class)))
        .collect::<Vec<_>>();
    eligible
        .get(stream.index(eligible.len()))
        .copied()
        .ok_or_else(|| format!("no subject realizes {shape:?}").into())
}

fn blob_identity(
    stream: &mut SeededStream,
    subject: &Subject,
    class: IdentityClass,
) -> Result<BlobId, Box<dyn Error>> {
    if class != IdentityClass::NearMiss {
        return Ok(subject.identity.target);
    }
    near_miss(
        &subject.identity.target,
        drawn_form(stream, BLOB_LENGTH_STEP),
    )
}

fn layout_identity(
    stream: &mut SeededStream,
    subject: &Subject,
    class: IdentityClass,
) -> Result<LayoutId, Box<dyn Error>> {
    if class != IdentityClass::NearMiss {
        return Ok(subject.identity.layout_id);
    }
    near_miss(
        &subject.identity.layout_id,
        drawn_form(stream, LAYOUT_LENGTH_STEP),
    )
}

/// One near miss in four keeps the digest and claims a longer length.
fn drawn_form(stream: &mut SeededStream, length_step: u64) -> NearMiss {
    if stream.below(4) == 0 {
        NearMiss::LongerBy(length_step)
    } else {
        NearMiss::DigestDigit(stream.index(DIGEST_DIGITS))
    }
}

/// A sink of `class` for an operation that would emit `emitted` bytes. Three
/// bounded sinks in four stop strictly inside the output; the fourth has a
/// budget of exactly the output, which must succeed.
fn drawn_sink(stream: &mut SeededStream, class: SinkClass, emitted: u64) -> OutputSink {
    let budget = if emitted == 0 {
        stream.between(0, IDLE_BUDGET_BYTES)
    } else if stream.below(4) == 0 {
        emitted
    } else {
        stream.between(0, emitted.saturating_sub(1))
    };
    match class {
        SinkClass::Unbounded => OutputSink::Unbounded,
        SinkClass::FailsFlush => OutputSink::FailsFlush,
        SinkClass::Stalls => OutputSink::StallsAfter(budget),
        SinkClass::Fails => OutputSink::FailsAfter(budget),
    }
}

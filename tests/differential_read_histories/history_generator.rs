//! This module owns turning a seed into a read history over a set of
//! subjects.
//!
//! The history first visits every lawful class combination once, then draws
//! further combinations that name a stored identity, and is shuffled, so no class is absent and no
//! class order is baked in. Every coordinate inside a class (which content,
//! which offset and length, which digest digit, which sink budget) is drawn
//! from the seeded stream. Generation consults nothing but the seed and the
//! subjects.

use std::error::Error;

use keep::{BlobId, ByteLength, ByteOffset, ByteRange, LayoutId};

use super::near_miss_identity::{DIGEST_DIGITS, NearMiss, near_miss};
use super::output_sink::OutputSink;
use super::read_operation::ReadOperation;
use super::seeded_stream::SeededStream;
use super::step_shape::{IdentityClass, OperationKind, RangeClass, SinkClass, StepShape};
use super::subjects::{Subject, Subjects};

/// How far a range may reach past its content, and the largest budget of a
/// sink on an operation that emits nothing.
const OVERSHOOT_BYTES: u64 = 1024;
/// How close to a chunk boundary a tight straddling range stays.
const TIGHT_STRADDLE_BYTES: u64 = 16;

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
/// Returns an error when `length` cannot cover every class combination, or
/// when no subject can realize a class.
pub(super) fn generate(
    seed: u64,
    subjects: &Subjects,
    length: usize,
) -> Result<Vec<GeneratedStep>, Box<dyn Error>> {
    let mut stream = SeededStream::new(seed);
    let mut shapes = StepShape::every();
    if length < shapes.len() {
        return Err("the history is too short to visit every class combination".into());
    }
    // Two thirds of the combinations name an identity no adapter holds, and
    // those steps all end in the same refusal. The remainder is drawn from
    // the stored combinations only, so most steps read real content.
    let stored = shapes
        .iter()
        .copied()
        .filter(|shape| shape.identity == IdentityClass::Stored)
        .collect::<Vec<_>>();
    while shapes.len() < length {
        let again = *stored
            .get(stream.index(stored.len()))
            .ok_or("no stored shape to repeat")?;
        shapes.push(again);
    }
    shuffle(&mut stream, &mut shapes);
    shapes
        .into_iter()
        .map(|shape| {
            Ok(GeneratedStep {
                shape,
                operation: operation(&mut stream, subjects, shape)?,
            })
        })
        .collect()
}

/// The operations of a generated history, in order.
pub(super) fn operations(steps: &[GeneratedStep]) -> Vec<ReadOperation> {
    steps.iter().map(|step| step.operation).collect()
}

fn shuffle(stream: &mut SeededStream, shapes: &mut [StepShape]) {
    for last in (1..shapes.len()).rev() {
        shapes.swap(last, stream.index(last.saturating_add(1)));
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
    let target = blob_identity(stream, subject, shape.identity)?;
    let layout_id = layout_identity(stream, subject, shape.identity)?;
    Ok(match (shape.kind, requested) {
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
            return Err("a range method was shaped without a range class".into());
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

const fn realizes(subject: &Subject, class: RangeClass) -> bool {
    match class {
        RangeClass::EmptyInterior => subject.length >= 2,
        RangeClass::Interior => subject.length >= 3,
        RangeClass::ChunkStraddling => !subject.interior_boundaries.is_empty(),
        RangeClass::Suffix | RangeClass::Whole => subject.length >= 1,
        RangeClass::EmptyAtStart
        | RangeClass::EmptyAtEnd
        | RangeClass::PastEnd
        | RangeClass::EmptyPastEnd
        | RangeClass::StartPastEnd
        | RangeClass::CoordinateLimit => true,
    }
}

fn blob_identity(
    stream: &mut SeededStream,
    subject: &Subject,
    class: IdentityClass,
) -> Result<BlobId, Box<dyn Error>> {
    if class != IdentityClass::NearMiss {
        return Ok(subject.identity.target);
    }
    // One near miss in four keeps the digest and claims one more byte.
    let change = if stream.below(4) == 0 {
        NearMiss::LengthPlusOne
    } else {
        NearMiss::DigestDigit(stream.index(DIGEST_DIGITS))
    };
    near_miss(&subject.identity.target, change)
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
        NearMiss::DigestDigit(stream.index(DIGEST_DIGITS)),
    )
}

/// A range of `class` against `subject`, as `(offset, length)` drawn from the stream.
fn drawn_range(
    stream: &mut SeededStream,
    subject: &Subject,
    class: RangeClass,
) -> Result<ByteRange, Box<dyn Error>> {
    let end = subject.length;
    let overshoot = stream.between(1, OVERSHOOT_BYTES);
    let (offset, length) = match class {
        RangeClass::EmptyAtStart => (0, 0),
        RangeClass::EmptyInterior => (stream.between(1, end.saturating_sub(1)), 0),
        RangeClass::EmptyAtEnd => (end, 0),
        RangeClass::Interior => {
            let offset = stream.between(1, end.saturating_sub(2));
            let room = end.saturating_sub(1).saturating_sub(offset);
            (offset, stream.between(1, room))
        }
        RangeClass::ChunkStraddling => straddling(stream, subject)?,
        RangeClass::Suffix => {
            let offset = stream.between(0, end.saturating_sub(1));
            (offset, end.saturating_sub(offset))
        }
        RangeClass::Whole => (0, end),
        RangeClass::PastEnd => {
            let offset = stream.between(0, end);
            (offset, end.saturating_sub(offset).saturating_add(overshoot))
        }
        RangeClass::EmptyPastEnd => (end.saturating_add(overshoot), 0),
        RangeClass::StartPastEnd => (
            end.saturating_add(overshoot),
            stream.between(1, OVERSHOOT_BYTES),
        ),
        RangeClass::CoordinateLimit => (u64::MAX.saturating_sub(overshoot), overshoot),
    };
    Ok(ByteRange::new(
        ByteOffset::new(offset),
        ByteLength::new(length),
    )?)
}

/// A range with one interior chunk boundary strictly inside it: tight around
/// the boundary half the time, anywhere across it otherwise.
fn straddling(stream: &mut SeededStream, subject: &Subject) -> Result<(u64, u64), Box<dyn Error>> {
    let boundaries = &subject.interior_boundaries;
    let boundary = *boundaries
        .get(stream.index(boundaries.len()))
        .ok_or("the subject has no interior chunk boundary")?;
    let after = subject.length.saturating_sub(boundary);
    let reach = if stream.below(2) == 0 {
        TIGHT_STRADDLE_BYTES
    } else {
        u64::MAX
    };
    let offset = boundary.saturating_sub(stream.between(1, boundary.min(reach)));
    let end = boundary.saturating_add(stream.between(1, after.min(reach)));
    Ok((offset, end.saturating_sub(offset)))
}

/// A sink of `class` for an operation that would emit `emitted` bytes. Three
/// bounded sinks in four stop strictly inside the output; the fourth has a
/// budget of exactly the output, which must succeed.
fn drawn_sink(stream: &mut SeededStream, class: SinkClass, emitted: u64) -> OutputSink {
    let budget = if emitted == 0 {
        stream.between(0, OVERSHOOT_BYTES)
    } else if stream.below(4) == 0 {
        emitted
    } else {
        stream.between(0, emitted.saturating_sub(1))
    };
    match class {
        SinkClass::Unbounded => OutputSink::Unbounded,
        SinkClass::Stalls => OutputSink::StallsAfter(budget),
        SinkClass::Fails => OutputSink::FailsAfter(budget),
    }
}

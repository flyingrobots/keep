//! This module owns drawing a requested range of a given class against one
//! subject, and deciding which subjects can realize a class.

use std::error::Error;

use keep::{ByteLength, ByteOffset, ByteRange};

use super::seeded_stream::SeededStream;
use super::step_shape::RangeClass;
use super::subjects::Subject;

/// How far a range may reach past its content.
const OVERSHOOT_BYTES: u64 = 1024;
/// How close to a chunk boundary a tight straddling range stays.
const TIGHT_STRADDLE_BYTES: u64 = 16;

/// Whether `subject` is long enough, or chunked enough, for `class`.
pub(super) const fn realizes(subject: &Subject, class: RangeClass) -> bool {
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

/// A range of `class` against `subject`, as `(offset, length)` drawn from the stream.
pub(super) fn drawn_range(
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

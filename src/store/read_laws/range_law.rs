//! This module owns the law that every requested range emits exactly that
//! slice, and that a range past the end refuses with nothing written.

use super::{
    ContentDifference, ReadLaw, ReadLawFixtureDefect, ReadLawObservation, ReadLawViolation,
    RefusalOracle, RefusalProbe,
};
use crate::store::ContentReads;
use crate::{BlobId, ByteLength, ByteOffset, ByteRange};

const LAW: ReadLaw = ReadLaw::RangesExactly;

/// Holds `view` to exact range reads of one present blob.
///
/// `expected` is the complete content of `target`. For each of `ranges`,
/// in order, the law requires `read_range(target, range)` to return a
/// receipt and emit exactly `expected[range]`; an empty range must emit
/// nothing. It then asks for the one-byte range that starts at the end of
/// the content and requires, in this order:
///
/// 1. the adapter returns an error, not a receipt;
/// 2. `oracle.past_end` recognises that error as the past-the-end refusal;
/// 3. nothing was written to the output.
///
/// The law calls the adapter, so it blocks and does I/O as the adapter
/// does. It materializes each emitted range in memory. It does not
/// intentionally panic.
///
/// # Errors
///
/// Returns a [`ReadLawViolation`] naming [`ReadLaw::RangesExactly`] and the
/// first requirement that did not hold, with the expected and the observed
/// state. A fixture the law cannot use is reported as
/// [`ReadLawObservation::FixtureDefect`] before the adapter is called for
/// that range: no ranges at all, or a range that is not inside `expected`.
pub fn ranges_exactly<C: ContentReads>(
    view: &C,
    oracle: &RefusalOracle<C>,
    target: BlobId,
    expected: &[u8],
    ranges: &[ByteRange],
) -> Result<(), ReadLawViolation<C>> {
    if ranges.is_empty() {
        return Err(defect(ReadLawFixtureDefect::NoRanges));
    }
    for requested in ranges {
        require_slice(view, target, expected, *requested)?;
    }
    require_past_end_refusal(view, oracle, target, expected.len())
}

fn require_slice<C: ContentReads>(
    view: &C,
    target: BlobId,
    expected: &[u8],
    requested: ByteRange,
) -> Result<(), ReadLawViolation<C>> {
    let slice = expected_slice(expected, requested).ok_or_else(|| {
        defect(ReadLawFixtureDefect::RangeOutsideContent {
            requested,
            content_length: expected.len(),
        })
    })?;
    let mut output = Vec::new();
    let _receipt = view
        .read_range(target, requested, &mut output)
        .map_err(|source| broken(ReadLawObservation::RangeRefused { requested, source }))?;
    ContentDifference::between(slice, &output).map_or(Ok(()), |difference| {
        Err(broken(ReadLawObservation::RangeContentMismatch {
            requested,
            difference,
        }))
    })
}

/// The bytes of `expected` that `requested` names, when it lies inside.
fn expected_slice(expected: &[u8], requested: ByteRange) -> Option<&[u8]> {
    let start = usize::try_from(requested.offset().get()).ok()?;
    let end = usize::try_from(requested.end().get()).ok()?;
    expected.get(start..end)
}

fn require_past_end_refusal<C: ContentReads>(
    view: &C,
    oracle: &RefusalOracle<C>,
    target: BlobId,
    content_length: usize,
) -> Result<(), ReadLawViolation<C>> {
    let requested = past_end_probe(content_length).ok_or_else(|| {
        defect(ReadLawFixtureDefect::PastEndProbeUnrepresentable { content_length })
    })?;
    let mut output = Vec::new();
    let observation = match view.read_range(target, requested, &mut output) {
        Ok(receipt) => ReadLawObservation::PastEndRangeServed { requested, receipt },
        Err(source) if !(oracle.past_end)(&source) => {
            ReadLawObservation::PastEndRefusalUnrecognized { requested, source }
        }
        Err(_) if output.is_empty() => return Ok(()),
        Err(_) => ReadLawObservation::RefusalEmittedBytes {
            probe: RefusalProbe::PastEndRange { requested },
            emitted: output.len(),
        },
    };
    Err(broken(observation))
}

/// The one-byte range that starts where content of `content_length` ends.
fn past_end_probe(content_length: usize) -> Option<ByteRange> {
    let end = u64::try_from(content_length).ok()?;
    ByteRange::new(ByteOffset::new(end), ByteLength::new(1)).ok()
}

const fn defect<C: ContentReads>(defect: ReadLawFixtureDefect) -> ReadLawViolation<C> {
    broken(ReadLawObservation::FixtureDefect(defect))
}

const fn broken<C: ContentReads>(observation: ReadLawObservation<C>) -> ReadLawViolation<C> {
    ReadLawViolation::new(LAW, observation)
}

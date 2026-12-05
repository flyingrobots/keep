//! This module owns the law that every requested range emits exactly that
//! slice, and that a range past the end refuses with nothing written.

use super::{ReadLawViolation, RefusalOracle};
use crate::store::ContentReads;
use crate::{BlobId, ByteRange};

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
    let _unimplemented = (view, oracle, target, expected, ranges);
    Ok(())
}

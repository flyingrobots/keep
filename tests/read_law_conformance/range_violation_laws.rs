//! Each requirement of `ranges_exactly` fails with its own typed
//! observation when the adapter breaks exactly that requirement.
//!
//! Size: small. Oracle: specified; each expected observation follows from
//! the named fault of `toy_adapter.rs` and the law's documented order.

use keep::ByteRange;
use keep::conformance::read_laws::{ReadLaw, ReadLawObservation, RefusalProbe, ranges_exactly};

use super::law_outcome::{Reported, TestResult, range, reported, shape};
use super::toy_adapter::{CONTENT_LENGTH, Fault, LEAKED_BYTES, TOY_ORACLE, ToyAdapter, ToyRefusal};

const LAW: ReadLaw = ReadLaw::RangesExactly;
/// The length of the one range these laws ask for.
const REQUESTED_LENGTH: usize = 8;

/// The range inside the toy content that these laws ask for.
const fn requested() -> Result<ByteRange, keep::ByteRangeError> {
    range(2, 8)
}

/// The one-byte range starting at the end of the toy content.
const fn past_end() -> Result<ByteRange, keep::ByteRangeError> {
    range(64, 1)
}

/// What `ranges_exactly` reports about a toy adapter committing `fault`.
fn reported_for(fault: Fault) -> Result<Reported<ToyAdapter>, Box<dyn std::error::Error>> {
    let toy = ToyAdapter::committing(fault)?;
    Ok(reported(ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[requested()?],
    )))
}

#[test]
fn a_refused_range_inside_the_blob_breaks_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::RangeRefuses)?;
    let asked = requested()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::RangeRefused { requested, source: ToyRefusal::Injected, .. }))
                if *requested == asked
        ),
        "expected RangeRefused for {asked:?}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn one_flipped_range_byte_breaks_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::RangeFlipsOneByte)?;
    let asked = requested()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::RangeContentMismatch { requested, difference, .. }))
                if *requested == asked
                    && shape(difference) == (REQUESTED_LENGTH, REQUESTED_LENGTH, 0)
        ),
        "expected RangeContentMismatch at the first byte of {asked:?}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_range_one_byte_short_breaks_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::RangeDropsLastByte)?;
    let asked = requested()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::RangeContentMismatch { requested, difference, .. }))
                if *requested == asked
                    && shape(difference) == (REQUESTED_LENGTH, 7, 7)
        ),
        "expected RangeContentMismatch of 8 expected and 7 observed bytes, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_served_range_past_the_end_breaks_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::PastEndServed)?;
    let probe = past_end()?;
    let served = ToyAdapter::committing(Fault::None)?.receipt(0, 0);
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::PastEndRangeServed { requested, receipt, .. }))
                if *requested == probe && *receipt == served
        ),
        "expected PastEndRangeServed for {probe:?}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn an_unrecognized_past_the_end_refusal_breaks_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::PastEndRefusedAsInjected)?;
    let probe = past_end()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::PastEndRefusalUnrecognized {
                requested,
                source: ToyRefusal::Injected,
                ..
            })) if *requested == probe
        ),
        "expected PastEndRefusalUnrecognized for {probe:?}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn bytes_written_before_a_past_the_end_refusal_break_ranges_exactly() -> TestResult {
    let broken = reported_for(Fault::PastEndWritesBeforeRefusing)?;
    let probe = past_end()?;
    assert!(
        matches!(
            &broken,
            Some((
                LAW,
                ReadLawObservation::RefusalEmittedBytes {
                    probe: RefusalProbe::PastEndRange { requested, .. },
                    emitted: LEAKED_BYTES,
                    ..
                }
            )) if *requested == probe
        ),
        "expected RefusalEmittedBytes of {LEAKED_BYTES} bytes at {probe:?}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn the_toy_content_is_as_long_as_these_laws_assume() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    assert_eq!(toy.content().len(), CONTENT_LENGTH);
    assert_eq!(u64::try_from(CONTENT_LENGTH)?, past_end()?.offset().get());
    Ok(())
}

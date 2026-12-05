//! `ranges_exactly` refuses a fixture it cannot use instead of passing
//! without having checked a range.
//!
//! Size: small. Oracle: specified; the adapter is honest, so the only
//! fault is the fixture's.

use keep::conformance::read_laws::{
    ReadLaw, ReadLawFixtureDefect, ReadLawObservation, ranges_exactly,
};

use super::law_outcome::{TestResult, range, reported};
use super::toy_adapter::{CONTENT_LENGTH, Fault, TOY_ORACLE, ToyAdapter};

#[test]
fn ranges_exactly_refuses_a_fixture_that_names_no_range() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    let refused = reported(ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[],
    ));
    assert!(
        matches!(
            &refused,
            Some((
                ReadLaw::RangesExactly,
                ReadLawObservation::FixtureDefect(ReadLawFixtureDefect::NoRanges)
            ))
        ),
        "expected the NoRanges fixture defect, observed {refused:?}"
    );
    Ok(())
}

#[test]
fn ranges_exactly_refuses_a_fixture_range_outside_the_content() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    let outside = range(60, 5)?;
    let refused = reported(ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[outside],
    ));
    assert!(
        matches!(
            &refused,
            Some((
                ReadLaw::RangesExactly,
                ReadLawObservation::FixtureDefect(ReadLawFixtureDefect::RangeOutsideContent {
                    requested,
                    content_length: CONTENT_LENGTH,
                    ..
                })
            )) if *requested == outside
        ),
        "expected the RangeOutsideContent fixture defect for {outside:?}, observed {refused:?}"
    );
    Ok(())
}

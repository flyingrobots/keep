//! A violation is an ordinary error: it names its law and suite version,
//! and its source is the adapter's own error.
//!
//! Size: small. Oracle: specified, from the documentation of
//! `ReadLawViolation`; the suite version is a change-detection pin.

use std::error::Error;

use keep::read_laws::{READ_LAW_SUITE_VERSION, ReadLaw, ranges_exactly, reconstructs_exactly};

use super::law_outcome::{TestResult, range};
use super::toy_adapter::{Fault, TOY_ORACLE, ToyAdapter, ToyRefusal};

#[test]
fn the_published_suite_is_version_one() {
    assert_eq!(READ_LAW_SUITE_VERSION.get(), 1);
}

#[test]
fn a_violation_names_its_law_and_suite_and_keeps_the_adapter_error_as_its_source() -> TestResult {
    let toy = ToyAdapter::committing(Fault::RangeRefuses)?;
    let outcome = ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[range(2, 8)?],
    );
    let report = outcome.as_ref().err().map(|violation| {
        (
            violation.law(),
            violation.suite_version(),
            violation.to_string(),
            violation
                .source()
                .and_then(|source| source.downcast_ref::<ToyRefusal>().copied()),
        )
    });
    assert_eq!(
        report,
        Some((
            ReadLaw::RangesExactly,
            READ_LAW_SUITE_VERSION,
            "read law ranges_exactly of suite version 1 is broken: expected a receipt for \
             the range at offset 2 of length 8, observed a refusal"
                .to_owned(),
            Some(ToyRefusal::Injected),
        ))
    );
    Ok(())
}

#[test]
fn a_violation_without_an_adapter_error_has_no_source() -> TestResult {
    let toy = ToyAdapter::committing(Fault::ReconstructionFlipsOneByte)?;
    let outcome = reconstructs_exactly(&toy, toy.target(), toy.layout_id(), toy.content());
    let report = outcome
        .as_ref()
        .err()
        .map(|violation| (violation.to_string(), violation.source().is_none()));
    assert_eq!(
        report,
        Some((
            "read law reconstructs_exactly of suite version 1 is broken: reconstruct emitted \
             other bytes: expected 64 bytes, observed 64 bytes, first difference at position 3"
                .to_owned(),
            true,
        ))
    );
    Ok(())
}

//! A violation is an ordinary error: it names its law and suite version,
//! and its source is the adapter's own error.
//!
//! Size: small. Oracle: specified, from the documentation of
//! `ReadLawViolation`; the suite version is a change-detection pin.

use std::error::Error;

use keep::conformance::read_laws::{
    READ_LAW_SUITE_VERSION, ReadLaw, absence_refuses, ranges_exactly, reconstructs_exactly,
};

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

/// The four spellings of the toy fixture's identities that a message must
/// not contain: each identity as `Display` and as `Debug` print it.
fn identity_spellings(toy: &ToyAdapter) -> [String; 4] {
    [
        toy.target().to_string(),
        format!("{:?}", toy.target()),
        toy.layout_id().to_string(),
        format!("{:?}", toy.layout_id()),
    ]
}

/// The message of the violation `outcome` reported, and how many of the
/// fixture's identity spellings occur in it.
fn message_and_identities<C: keep::ContentReads>(
    outcome: &Result<(), keep::conformance::read_laws::ReadLawViolation<C>>,
    toy: &ToyAdapter,
) -> Option<(String, usize)> {
    let message = outcome.as_ref().err()?.to_string();
    let named = identity_spellings(toy)
        .iter()
        .filter(|spelling| message.contains(spelling.as_str()))
        .count();
    Some((message, named))
}

#[test]
fn an_unequal_receipt_message_states_the_mismatch_and_names_no_identity() -> TestResult {
    let toy = ToyAdapter::committing(Fault::ExactLayoutReceiptDiffers)?;
    let outcome = reconstructs_exactly(&toy, toy.target(), toy.layout_id(), toy.content());
    assert_eq!(
        message_and_identities(&outcome, &toy),
        Some((
            "read law reconstructs_exactly of suite version 1 is broken: expected equal \
             receipts from reconstruct and reconstruct_layout, observed unequal receipts"
                .to_owned(),
            0,
        ))
    );
    Ok(())
}

#[test]
fn a_served_past_the_end_message_states_the_range_and_names_no_identity() -> TestResult {
    let toy = ToyAdapter::committing(Fault::PastEndServed)?;
    let outcome = ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[range(2, 8)?],
    );
    assert_eq!(
        message_and_identities(&outcome, &toy),
        Some((
            "read law ranges_exactly of suite version 1 is broken: expected a refusal of \
             the range at offset 64 of length 1 past the end, observed a receipt"
                .to_owned(),
            0,
        ))
    );
    Ok(())
}

#[test]
fn a_served_absent_blob_message_names_no_identity() -> TestResult {
    let toy = ToyAdapter::committing(Fault::AbsentServed)?;
    let outcome = absence_refuses(&toy, &TOY_ORACLE, ToyAdapter::absent_target()?);
    assert_eq!(
        message_and_identities(&outcome, &toy),
        Some((
            "read law absence_refuses of suite version 1 is broken: expected a refusal of \
             the absent blob, observed a receipt"
                .to_owned(),
            0,
        ))
    );
    Ok(())
}

#[test]
fn the_identity_spellings_these_laws_search_for_are_distinct_and_not_empty() -> TestResult {
    let toy = ToyAdapter::committing(Fault::None)?;
    let spellings = identity_spellings(&toy);
    let distinct: std::collections::BTreeSet<&str> = spellings.iter().map(String::as_str).collect();
    assert_eq!(distinct.len(), 4);
    assert!(spellings.iter().all(|spelling| spelling.len() >= 64));
    Ok(())
}

#[test]
fn a_leaking_past_the_end_refusal_message_states_the_probe_and_names_no_identity() -> TestResult {
    let toy = ToyAdapter::committing(Fault::PastEndWritesBeforeRefusing)?;
    let outcome = ranges_exactly(
        &toy,
        &TOY_ORACLE,
        toy.target(),
        toy.content(),
        &[range(2, 8)?],
    );
    assert_eq!(
        message_and_identities(&outcome, &toy),
        Some((
            "read law ranges_exactly of suite version 1 is broken: expected the refusal of \
             the range at offset 64 of length 1 to write nothing, observed 2 bytes written"
                .to_owned(),
            0,
        ))
    );
    Ok(())
}

#[test]
fn a_leaking_absence_refusal_message_states_the_probe_and_names_no_identity() -> TestResult {
    let toy = ToyAdapter::committing(Fault::AbsentWritesBeforeRefusing)?;
    let outcome = absence_refuses(&toy, &TOY_ORACLE, ToyAdapter::absent_target()?);
    assert_eq!(
        message_and_identities(&outcome, &toy),
        Some((
            "read law absence_refuses of suite version 1 is broken: expected the refusal of \
             the absent blob to write nothing, observed 2 bytes written"
                .to_owned(),
            0,
        ))
    );
    Ok(())
}

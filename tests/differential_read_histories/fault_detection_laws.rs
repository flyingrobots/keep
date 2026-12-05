//! The differential law reports a view with one seeded fault, at the first
//! step the fault affects, with a reduced history of one step.
//!
//! Subject: oracle calibration; these laws show the comparison can fail and
//! establish nothing about the durable adapter. Size: small. The left view
//! is the reference store and the right view is the same store with one
//! fault, so every difference is the fault's. Oracle: the steps a fault
//! affects are derived from the fault's definition and the reference
//! store's own observations, without running the faulty view.

use std::error::Error;

use keep::{ByteLength, ByteOffset, ByteRange};

use super::differential_law::{DivergenceReport, indistinguishable};
use super::divergent_reads::{DivergentReads, SeededFault, digest_text};
use super::history_generator::operations;
use super::history_runner::observe;
use super::observation::{Observation, OutcomeClass, Refusal};
use super::output_sink::OutputSink;
use super::read_operation::ReadOperation;
use super::recorded_seeds::{FIRST_SEED, ReferenceCase, reference_case};

type TestResult = Result<(), Box<dyn Error>>;

/// The seed the fault-detection laws generate from.
const SEED: u64 = FIRST_SEED;

/// The report of the reference store against itself with `fault`.
fn report(
    case: &ReferenceCase,
    fault: SeededFault<'_>,
) -> Result<Box<DivergenceReport>, Box<dyn Error>> {
    let faulty = DivergentReads::new(&case.reference.store, fault);
    indistinguishable(
        SEED,
        &operations(&case.steps),
        &case.reference.store,
        &faulty,
    )
    .err()
    .ok_or_else(|| format!("the law did not report {fault:?}").into())
}

/// The first generated step `affected` selects, given the operation and what
/// the unfaulted reference store shows for it.
fn first_affected(
    case: &ReferenceCase,
    affected: impl Fn(ReadOperation, &Observation) -> bool,
) -> Option<usize> {
    operations(&case.steps)
        .into_iter()
        .position(|operation| affected(operation, &observe(&case.reference.store, operation)))
}

/// The one step of a reduced history, with the left and the right observation of it.
type SoleStep<'report> = (ReadOperation, &'report Observation, &'report Observation);

/// The one step of a reduced history, and both observations of it.
fn sole_step(report: &DivergenceReport) -> Result<SoleStep<'_>, Box<dyn Error>> {
    let [operation] = report.reduced.as_slice() else {
        return Err(format!("the history was not reduced to one step:\n{report}").into());
    };
    let divergence = report
        .reduced_divergence
        .as_ref()
        .ok_or("the reduced history did not reproduce")?;
    Ok((*operation, &divergence.left, &divergence.right))
}

fn out_of_bounds(observed: &Observation) -> bool {
    observed.outcome() == OutcomeClass::RangeOutOfBounds
}

#[test]
fn a_range_that_loses_its_final_byte_is_reported_at_the_first_affected_step_and_reduced_to_one_byte()
-> TestResult {
    let case = reference_case(SEED)?;
    let multi_chunk = case
        .subjects
        .stored
        .iter()
        .find(|subject| !subject.interior_boundaries.is_empty())
        .ok_or("no multi-chunk subject")?;
    let boundary = *multi_chunk
        .interior_boundaries
        .first()
        .ok_or("no interior boundary")?;
    let report = report(
        &case,
        SeededFault::DropsFinalByteOfRangesEndingPast(boundary),
    )?;
    // The final byte reaches the output exactly when the unfaulted output
    // holds the whole range, or stops one byte short of it.
    let affected = first_affected(&case, |operation, observed| {
        operation.requested().is_some_and(|requested| {
            let accepted = observed
                .output()
                .map_or(0, |output| output.as_slice().len());
            let whole = usize::try_from(requested.length().get()).unwrap_or(usize::MAX);
            requested.end().get() > boundary
                && !requested.is_empty()
                && match observed.outcome() {
                    OutcomeClass::RangeRead => true,
                    OutcomeClass::OutputStalled | OutcomeClass::OutputFailed => {
                        accepted.checked_add(1) == Some(whole)
                    }
                    _ => false,
                }
        })
    });
    assert_eq!(Some(report.first.index), affected, "{report}");
    let (operation, left, right) = sole_step(&report)?;
    assert_eq!(
        (operation.requested(), operation.sink()),
        (
            Some(ByteRange::new(
                ByteOffset::new(boundary),
                ByteLength::new(1)
            )?),
            Some(OutputSink::Unbounded)
        ),
        "{report}"
    );
    // Only the bytes differ: the faulty receipt is the honest one.
    assert!(
        matches!((left, right), (
            Observation::RangeRead { evidence: honest, output: whole },
            Observation::RangeRead { evidence: claimed, output: short },
        ) if honest == claimed && whole.as_slice().len() == 1 && short.as_slice().is_empty()),
        "{report}"
    );
    Ok(())
}

#[test]
fn an_out_of_bounds_range_refused_as_absence_is_reported_with_both_refusal_classes() -> TestResult {
    let case = reference_case(SEED)?;
    let report = report(&case, SeededFault::RefusesOutOfBoundsAsAbsence)?;
    let affected = first_affected(&case, |_, observed| out_of_bounds(observed));
    assert_eq!(Some(report.first.index), affected, "{report}");
    let (operation, left, right) = sole_step(&report)?;
    assert_eq!(operation.sink(), Some(OutputSink::Unbounded), "{report}");
    assert!(
        matches!(
            (left, right),
            (
                Observation::Refused {
                    refusal: Refusal::RangeOutOfBounds { .. },
                    ..
                },
                Observation::Refused {
                    refusal: Refusal::BlobAbsent { .. } | Refusal::LayoutAbsent { .. },
                    ..
                },
            )
        ),
        "{report}"
    );
    Ok(())
}

#[test]
fn a_blob_served_under_a_near_miss_identity_is_reported_against_the_refusal() -> TestResult {
    let case = reference_case(SEED)?;
    let stored = case
        .reference
        .stored
        .iter()
        .map(|identity| identity.target)
        .collect::<Vec<_>>();
    let report = report(&case, SeededFault::MatchesBlobsByDigestAlone(&stored))?;
    let affected = first_affected(&case, |operation, observed| {
        let named = match operation {
            ReadOperation::ContainsBlob { target }
            | ReadOperation::Reconstruct { target, .. }
            | ReadOperation::ReadRange { target, .. } => Some(target),
            ReadOperation::ReconstructLayout { .. } | ReadOperation::ReadLayoutRange { .. } => None,
        };
        let refused = matches!(
            observed.outcome(),
            OutcomeClass::NotPresent | OutcomeClass::BlobAbsent
        );
        refused
            && named.is_some_and(|target| {
                stored
                    .iter()
                    .any(|held| digest_text(*held) == digest_text(target))
            })
    });
    assert!(affected.is_some(), "no near miss keeps a stored digest");
    assert_eq!(Some(report.first.index), affected, "{report}");
    let (_, left, right) = sole_step(&report)?;
    assert!(
        matches!(
            left.outcome(),
            OutcomeClass::NotPresent | OutcomeClass::BlobAbsent
        ) && matches!(
            right.outcome(),
            OutcomeClass::Present | OutcomeClass::Reconstructed | OutcomeClass::RangeRead
        ),
        "{report}"
    );
    Ok(())
}

#[test]
fn two_views_that_agree_on_an_unclassified_refusal_are_still_reported() -> TestResult {
    let case = reference_case(SEED)?;
    let fault = SeededFault::RefusesOutOfBoundsOutsideTheVocabulary;
    let (left, right) = (
        DivergentReads::new(&case.reference.store, fault),
        DivergentReads::new(&case.reference.store, fault),
    );
    let report = indistinguishable(SEED, &operations(&case.steps), &left, &right)
        .err()
        .ok_or("agreement on an unclassified refusal passed the law")?;
    let affected = first_affected(&case, |_, observed| out_of_bounds(observed));
    assert_eq!(Some(report.first.index), affected, "{report}");
    assert_eq!(report.first.left, report.first.right, "{report}");
    assert_eq!(
        report.first.left.outcome(),
        OutcomeClass::Unclassified,
        "{report}"
    );
    Ok(())
}

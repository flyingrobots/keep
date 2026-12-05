//! Each requirement of `reconstructs_exactly` fails with its own typed
//! observation when the adapter breaks exactly that requirement.
//!
//! Size: small. Oracle: specified; each expected observation follows from
//! the named fault of `toy_adapter.rs` and the law's documented order.

use keep::conformance::read_laws::{
    Membership, ReadLaw, ReadLawObservation, ReconstructionEntry, reconstructs_exactly,
};

use super::law_outcome::{Reported, TestResult, reported, shape};
use super::toy_adapter::{CONTENT_LENGTH, FLIPPED_POSITION, Fault, ToyAdapter, ToyRefusal};

const LAW: ReadLaw = ReadLaw::ReconstructsExactly;

/// What `reconstructs_exactly` reports about a toy adapter committing `fault`.
fn reported_for(fault: Fault) -> Result<Reported<ToyAdapter>, Box<dyn std::error::Error>> {
    let toy = ToyAdapter::committing(fault)?;
    Ok(reported(reconstructs_exactly(
        &toy,
        toy.target(),
        toy.layout_id(),
        toy.content(),
    )))
}

#[test]
fn a_membership_failure_breaks_reconstructs_exactly() -> TestResult {
    let toy = ToyAdapter::committing(Fault::MembershipFails)?;
    let broken = reported(reconstructs_exactly(
        &toy,
        toy.target(),
        toy.layout_id(),
        toy.content(),
    ));
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::MembershipUnanswered { target, source: ToyRefusal::Injected, .. }))
                if *target == toy.target()
        ),
        "expected MembershipUnanswered with the injected failure, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_present_blob_reported_absent_breaks_reconstructs_exactly() -> TestResult {
    let toy = ToyAdapter::committing(Fault::PresentReportedAbsent)?;
    let broken = reported(reconstructs_exactly(
        &toy,
        toy.target(),
        toy.layout_id(),
        toy.content(),
    ));
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::MembershipMismatch {
                target,
                expected: Membership::Present,
                observed: Membership::Absent,
                ..
            })) if *target == toy.target()
        ),
        "expected MembershipMismatch present/absent, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_refused_reconstruction_breaks_reconstructs_exactly() -> TestResult {
    let broken = reported_for(Fault::ReconstructionRefuses)?;
    assert!(
        matches!(
            &broken,
            Some((
                LAW,
                ReadLawObservation::ReconstructionRefused {
                    entry: ReconstructionEntry::Automatic,
                    source: ToyRefusal::Injected,
                    ..
                }
            ))
        ),
        "expected ReconstructionRefused from reconstruct, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn one_flipped_reconstructed_byte_breaks_reconstructs_exactly() -> TestResult {
    let broken = reported_for(Fault::ReconstructionFlipsOneByte)?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::ReconstructedContentMismatch {
                entry: ReconstructionEntry::Automatic,
                difference,
                ..
            })) if shape(difference) == (CONTENT_LENGTH, CONTENT_LENGTH, FLIPPED_POSITION)
        ),
        "expected ReconstructedContentMismatch from reconstruct at position \
         {FLIPPED_POSITION}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_refused_exact_layout_breaks_reconstructs_exactly() -> TestResult {
    let broken = reported_for(Fault::ExactLayoutRefuses)?;
    assert!(
        matches!(
            &broken,
            Some((
                LAW,
                ReadLawObservation::ReconstructionRefused {
                    entry: ReconstructionEntry::ExactLayout,
                    source: ToyRefusal::Injected,
                    ..
                }
            ))
        ),
        "expected ReconstructionRefused from reconstruct_layout, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn one_flipped_exact_layout_byte_breaks_reconstructs_exactly() -> TestResult {
    let broken = reported_for(Fault::ExactLayoutFlipsOneByte)?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::ReconstructedContentMismatch {
                entry: ReconstructionEntry::ExactLayout,
                difference,
                ..
            })) if shape(difference) == (CONTENT_LENGTH, CONTENT_LENGTH, FLIPPED_POSITION)
        ),
        "expected ReconstructedContentMismatch from reconstruct_layout at position \
         {FLIPPED_POSITION}, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn unequal_receipts_break_reconstructs_exactly() -> TestResult {
    let broken = reported_for(Fault::ExactLayoutReceiptDiffers)?;
    let honest = ToyAdapter::committing(Fault::None)?;
    let automatic = honest.receipt(CONTENT_LENGTH, 0);
    let exact_layout = honest.receipt(CONTENT_LENGTH, 1);
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::ReceiptMismatch { automatic: first, exact_layout: second, .. }))
                if *first == automatic && *second == exact_layout
        ),
        "expected ReceiptMismatch of {automatic:?} and {exact_layout:?}, observed {broken:?}"
    );
    Ok(())
}

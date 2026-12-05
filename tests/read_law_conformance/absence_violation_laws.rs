//! Each requirement of `absence_refuses` fails with its own typed
//! observation when the adapter breaks exactly that requirement.
//!
//! Size: small. Oracle: specified; each expected observation follows from
//! the named fault of `toy_adapter.rs` and the law's documented order.

use keep::read_laws::{Membership, ReadLaw, ReadLawObservation, absence_refuses};

use super::law_outcome::{Reported, TestResult, reported};
use super::toy_adapter::{Fault, LEAKED_BYTES, TOY_ORACLE, ToyAdapter, ToyReceipt, ToyRefusal};

const LAW: ReadLaw = ReadLaw::AbsenceRefuses;

/// What `absence_refuses` reports about a toy adapter committing `fault`.
fn reported_for(fault: Fault) -> Result<Reported<ToyAdapter>, Box<dyn std::error::Error>> {
    let toy = ToyAdapter::committing(fault)?;
    Ok(reported(absence_refuses(
        &toy,
        &TOY_ORACLE,
        ToyAdapter::absent_target()?,
    )))
}

#[test]
fn a_membership_failure_breaks_absence_refuses() -> TestResult {
    let broken = reported_for(Fault::MembershipFails)?;
    let absent = ToyAdapter::absent_target()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::MembershipUnanswered { target, source: ToyRefusal::Injected }))
                if *target == absent
        ),
        "expected MembershipUnanswered with the injected failure, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn an_absent_blob_reported_present_breaks_absence_refuses() -> TestResult {
    let broken = reported_for(Fault::AbsentReportedPresent)?;
    let absent = ToyAdapter::absent_target()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::MembershipMismatch {
                target,
                expected: Membership::Absent,
                observed: Membership::Present,
            })) if *target == absent
        ),
        "expected MembershipMismatch absent/present, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn a_served_absent_blob_breaks_absence_refuses() -> TestResult {
    let broken = reported_for(Fault::AbsentServed)?;
    let absent = ToyAdapter::absent_target()?;
    let served = ToyReceipt {
        emitted: 0,
        exact_layout_stamp: 0,
    };
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::AbsentBlobServed { target, receipt }))
                if *target == absent && *receipt == served
        ),
        "expected AbsentBlobServed, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn an_unrecognized_absence_refusal_breaks_absence_refuses() -> TestResult {
    let broken = reported_for(Fault::AbsentRefusedAsInjected)?;
    let absent = ToyAdapter::absent_target()?;
    assert!(
        matches!(
            &broken,
            Some((LAW, ReadLawObservation::AbsenceRefusalUnrecognized {
                target,
                source: ToyRefusal::Injected,
            })) if *target == absent
        ),
        "expected AbsenceRefusalUnrecognized, observed {broken:?}"
    );
    Ok(())
}

#[test]
fn bytes_written_before_an_absence_refusal_break_absence_refuses() -> TestResult {
    let broken = reported_for(Fault::AbsentWritesBeforeRefusing)?;
    assert!(
        matches!(
            &broken,
            Some((
                LAW,
                ReadLawObservation::RefusalEmittedBytes {
                    emitted: LEAKED_BYTES
                }
            ))
        ),
        "expected RefusalEmittedBytes of {LEAKED_BYTES} bytes, observed {broken:?}"
    );
    Ok(())
}

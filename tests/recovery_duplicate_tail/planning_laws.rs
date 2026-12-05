//! Fingerprint-bound laws: duplicate records never reach a discard plan.

use std::error::Error;

use keep::{
    RecoveryStage, RecoveryStageAssessment, RecoveryStageDiscardPlanError,
    RecoveryStageDiscardReason, RecoveryStageMetadata, SegmentReadPolicy,
    admit_recovery_stage_bytes, assess_recovery_stage, fingerprint_recovery_stage,
    plan_recovery_stage_discard,
};

use super::stage_outcome::{StageOutcome, refusal_outcome};
use super::{
    PARTIAL_RECORD_HEADER_HEX, PARTIAL_RECORD_PAYLOAD_HEX, PARTIAL_SEAL_HEX, one_zero_duplicate,
    retained,
};

/// Where the public route from observed bytes to a discard plan ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DiscardRoute {
    /// Assessment refused, so no assessment exists to plan from.
    AssessmentRefused(StageOutcome),
    /// A discard plan was issued for this reason.
    Planned(RecoveryStageDiscardReason),
    /// Assessment succeeded and planning refused.
    Unplannable(RecoveryStageDiscardPlanError),
}

/// Fingerprints, admits, assesses and plans discard for one segment stage.
///
/// # Errors
///
/// Returns the fingerprint or byte-admission failure; assessment and planning
/// refusals are reported in the returned route.
pub fn discard_route(bytes: &[u8]) -> Result<DiscardRoute, Box<dyn Error>> {
    let stage = RecoveryStage::Segment;
    let metadata = RecoveryStageMetadata::new(stage, u64::try_from(bytes.len())?)?;
    let fingerprint = fingerprint_recovery_stage(metadata, bytes)?;
    let admitted = admit_recovery_stage_bytes(stage, fingerprint, bytes)?;
    Ok(
        match assess_recovery_stage(&admitted, SegmentReadPolicy::MAXIMUM) {
            Err(error) => DiscardRoute::AssessmentRefused(refusal_outcome(&error)),
            Ok(assessed) => planned(&assessed),
        },
    )
}

const fn planned(assessed: &RecoveryStageAssessment<'_>) -> DiscardRoute {
    match plan_recovery_stage_discard(assessed) {
        Ok(request) => DiscardRoute::Planned(request.reason()),
        Err(error) => DiscardRoute::Unplannable(error),
    }
}

fn duplicate_refusal() -> Result<DiscardRoute, Box<dyn Error>> {
    Ok(DiscardRoute::AssessmentRefused(StageOutcome::Duplicate(
        one_zero_duplicate()?,
    )))
}

// Size: small. Oracle: KEEP-RECOVERY-010; fingerprint-bound duplicate
// corruption cannot authorize discard. Delete only if a stronger assessment
// law subsumes this precise refusal.
#[test]
fn duplicate_records_before_a_partial_record_header_cannot_be_planned_for_discard()
-> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_RECORD_HEADER_HEX)?;
    assert_eq!(discard_route(&bytes)?, duplicate_refusal()?);
    Ok(())
}

// Size: small. Oracle and deletion criterion as the partial-record-header law.
#[test]
fn duplicate_records_before_a_partial_record_payload_cannot_be_planned_for_discard()
-> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_RECORD_PAYLOAD_HEX)?;
    assert_eq!(discard_route(&bytes)?, duplicate_refusal()?);
    Ok(())
}

// Size: small. Oracle and deletion criterion as the partial-record-header law.
#[test]
fn duplicate_records_before_a_partial_seal_cannot_be_planned_for_discard()
-> Result<(), Box<dyn Error>> {
    let bytes = retained(PARTIAL_SEAL_HEX)?;
    assert_eq!(discard_route(&bytes)?, duplicate_refusal()?);
    Ok(())
}

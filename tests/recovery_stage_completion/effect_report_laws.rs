//! Truthful effect-report laws for complete-stage recovery failures.
//!
//! Oracle: specified. A failure may name only what this invocation knows: the
//! outcome the storage port returned before a failed directory
//! synchronization, and no effect or absence of effect for a capability that
//! itself returned an error. Expected text is written out, not derived from
//! the production formatter.

use std::error::Error;

use keep::{
    RecoveryStage, RecoveryStageCompletionError, RecoveryStageCompletionPool,
    RecoveryStageCompletionStorageError, RecoveryStageDiscardOutcome,
    RecoveryStageDiscardStorageError, RecoveryStagePoolOutcome, execute_recovery_stage_completion,
};

use super::storage_double::StageCompletionDouble;
use super::{SEGMENT_HEX, completion_request, fixture};

#[test]
fn staging_sync_failure_reports_the_removal_this_invocation_performed() -> Result<(), Box<dyn Error>>
{
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage = StageCompletionDouble::new(Some(request.evidence()), None)
        .fail_next_staging_synchronization();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected staging synchronization failure was ignored")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::SynchronizeStaging {
                stage: RecoveryStage::Segment,
                outcome: RecoveryStageDiscardOutcome::Removed,
                ..
            }
        ),
        "typed removal outcome must survive the failed sync, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "failed to synchronize staging after current.seg Removed (durability unconfirmed): \
         injected staging synchronization failure",
        "the message must name this invocation's removal without claiming durability"
    );
    Ok(())
}

#[test]
fn staging_sync_failure_on_an_absent_retry_claims_no_removal() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage =
        StageCompletionDouble::new(None, Some(request)).fail_next_staging_synchronization();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected staging synchronization failure was ignored")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::SynchronizeStaging {
                stage: RecoveryStage::Segment,
                outcome: RecoveryStageDiscardOutcome::AlreadyAbsent,
                ..
            }
        ),
        "typed absent-retry outcome must survive the failed sync, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "failed to synchronize staging after current.seg AlreadyAbsent (durability unconfirmed): \
         injected staging synchronization failure",
        "a retry that found the stage absent must not claim a removal"
    );
    Ok(())
}

#[test]
fn pool_sync_failure_reports_the_link_this_invocation_performed() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage =
        StageCompletionDouble::new(Some(request.evidence()), None).fail_next_pool_synchronization();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected pool synchronization failure was ignored")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::SynchronizePool {
                pool: RecoveryStageCompletionPool::Segments,
                outcome: RecoveryStagePoolOutcome::Linked,
                ..
            }
        ),
        "typed link outcome must survive the failed sync, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "failed to synchronize the segments pool after Linked (durability unconfirmed): \
         injected pool synchronization failure",
        "the message must name this invocation's link without claiming durability"
    );
    Ok(())
}

#[test]
fn pool_sync_failure_on_a_pooled_retry_claims_no_link() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage = StageCompletionDouble::new(Some(request.evidence()), Some(request))
        .fail_next_pool_synchronization();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected pool synchronization failure was ignored")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::SynchronizePool {
                pool: RecoveryStageCompletionPool::Segments,
                outcome: RecoveryStagePoolOutcome::AlreadyPresent,
                ..
            }
        ),
        "typed admission outcome must survive the failed sync, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "failed to synchronize the segments pool after AlreadyPresent (durability unconfirmed): \
         injected pool synchronization failure",
        "a retry that admitted an existing pool entry must not claim a link"
    );
    Ok(())
}

#[test]
fn stage_removal_error_claims_neither_a_removal_nor_its_absence() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage =
        StageCompletionDouble::new(Some(request.evidence()), None).fail_next_stage_removal();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected stage removal failure was ignored")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::RemoveStage {
                source: RecoveryStageDiscardStorageError::Storage { .. },
            }
        ),
        "the removal-capability failure must stay typed, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "completed stage removal stopped (effects unconfirmed): \
         recovery stage removal failed: injected stage removal failure",
        "a removal-capability error does not prove the stage was kept"
    );
    Ok(())
}

#[test]
fn link_or_admission_error_claims_neither_a_link_nor_its_absence() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage = StageCompletionDouble::new(None, None);

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("a request with neither stage nor pool entry was completed")?;

    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::LinkOrAdmit { target, source }
                if *target == request.target()
                    && matches!(
                        source.as_ref(),
                        RecoveryStageCompletionStorageError::Missing { request: missing }
                            if *missing == request
                    )
        ),
        "the link-capability refusal must stay typed, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "segments recovery target link or admission stopped (effects unconfirmed): \
         current.seg and its segments pool coordinate are both absent",
        "a link-capability error does not prove the pool was left unchanged"
    );
    Ok(())
}

#[test]
fn link_error_after_the_link_took_effect_does_not_deny_the_link() -> Result<(), Box<dyn Error>> {
    let bytes = fixture(SEGMENT_HEX)?;
    let request = completion_request(RecoveryStage::Segment, &bytes)?;
    let mut storage = StageCompletionDouble::new(Some(request.evidence()), None)
        .fail_next_link_after_its_effect();

    let error = execute_recovery_stage_completion(&mut storage, request)
        .err()
        .ok_or("injected post-link failure was ignored")?;

    assert_eq!(
        storage.pool(),
        Some(request),
        "the double must have linked before failing, or this law proves nothing"
    );
    assert!(
        matches!(
            &error,
            RecoveryStageCompletionError::LinkOrAdmit { target, source }
                if *target == request.target()
                    && matches!(
                        source.as_ref(),
                        RecoveryStageCompletionStorageError::Storage { .. }
                    )
        ),
        "the post-link failure must stay typed, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "segments recovery target link or admission stopped (effects unconfirmed): \
         recovery stage completion failed: injected failure after the link took effect",
        "a link that took effect must not be reported as a link that failed"
    );
    Ok(())
}

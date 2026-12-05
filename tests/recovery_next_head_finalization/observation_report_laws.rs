//! Truthful current-head observation laws for next-head finalization refusals.
//!
//! Oracle: specified. `verify_current` observes names under writer authority;
//! it does not prove that the root directory entry naming `HEAD` has been
//! synchronized, so its refusals may say "observed" and never "durable".
//! Expected text is written out, not derived from the production formatter.

use std::error::Error;
use std::io;

use keep::{CatalogRestartError, CatalogRestartPhase, RecoveryNextHeadFinalizationStorageError};

use super::{CATALOG_ONE_HEX, HEAD_ONE_HEX, SEGMENT_HEX, fixture, initial_request};

#[test]
fn current_head_mismatch_reports_an_observation_without_claiming_durability()
-> Result<(), Box<dyn Error>> {
    let segment = fixture(SEGMENT_HEX)?;
    let catalog = fixture(CATALOG_ONE_HEX)?;
    let head = fixture(HEAD_ONE_HEX)?;
    let request = initial_request(&head, &catalog, &segment)?;

    let refusal = RecoveryNextHeadFinalizationStorageError::CurrentMismatch {
        expected: request.expectation(),
        observed: None,
    };

    assert_eq!(
        refusal.to_string(),
        "observed head does not match expected generation None digest None; observed None",
        "a head mismatch is a name observation, not a durability claim"
    );
    Ok(())
}

#[test]
fn current_view_failure_reports_an_observation_without_claiming_durability() {
    let refusal = RecoveryNextHeadFinalizationStorageError::CurrentView {
        source: Box::new(CatalogRestartError::Io {
            phase: CatalogRestartPhase::ReadHead,
            source: io::Error::other("injected head read failure"),
        }),
    };

    assert_eq!(
        refusal.to_string(),
        "observed current view is invalid: catalog restart ReadHead failed",
        "a current-view failure is a name observation, not a durability claim"
    );
}

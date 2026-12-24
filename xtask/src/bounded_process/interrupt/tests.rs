//! This module owns terminal-signal guard state-transition laws.

use signal_hook::consts::{SIGINT, SIGTERM};

use std::sync::{Arc, Mutex};

use super::{
    DispatchOutcome, InterruptController, InterruptState, SignalAdmission, dispatch_signal,
};
use crate::bounded_process::ProcessError;

#[test]
fn first_terminal_signal_becomes_one_observed_refusal() {
    let state = InterruptState::new();

    assert!(matches!(state.interrupt(SIGINT), SignalAdmission::First));
    assert_eq!(state.observe(), Some(SIGINT));
    assert_eq!(state.unobserved(), None);
}

#[test]
fn retirement_detects_an_unobserved_terminal_signal() {
    let state = InterruptState::new();

    assert!(matches!(state.interrupt(SIGTERM), SignalAdmission::First));
    assert_eq!(state.unobserved(), Some(SIGTERM));
}

#[test]
fn a_second_terminal_signal_requires_default_termination() {
    let state = InterruptState::new();

    assert!(matches!(state.interrupt(SIGINT), SignalAdmission::First));
    assert!(matches!(
        state.interrupt(SIGTERM),
        SignalAdmission::Repeated
    ));
    assert_eq!(state.observe(), Some(SIGINT));
}

/// A child ends just before the signal, inside a scope with cleanup to do.
#[test]
fn a_retiring_child_leaves_the_signal_to_a_live_outer_scope() -> Result<(), ProcessError> {
    let controller = InterruptController {
        registry: Arc::new(Mutex::new(Vec::new())),
    };
    let outer = controller.register("outer scope")?;
    let child = controller.register("child")?;

    assert!(matches!(
        dispatch_signal(&controller.registry, SIGTERM),
        Ok(DispatchOutcome::Admitted)
    ));
    let taken_by_child = child.retire();
    // Observed before any assertion, so that no guard ends the test process.
    let refused = (child.refusal("child"), outer.retire());
    assert!(outer.refusal("outer scope").is_some());
    assert!(refused.0.is_some());
    assert_eq!(taken_by_child, None, "the outer scope could not clean up");
    assert_eq!(refused.1, Some(SIGTERM), "the last scope lost the signal");
    Ok(())
}

//! This module owns phase boundaries inside one measurement.

use crate::allocation_event::AllocationEvent;
use crate::event_log;

/// Phases one measurement admits, including the initial phase.
pub(crate) const PHASE_LIMIT: usize = 16;

/// The name of a phase, such as `"stage"` or `"commit"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseLabel(&'static str);

impl PhaseLabel {
    /// Names a phase.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// The phase's name.
    pub const fn name(self) -> &'static str {
        self.0
    }
}

/// Marks phase boundaries between public calls inside a measured operation.
///
/// Labels live in a fixed array, so starting a phase never allocates and
/// never disturbs the figures it delimits. Starting more than 16 phases
/// (the initial one included) makes the measurement refuse with
/// [`crate::MeterRefusal::PhaseLimitExceeded`].
#[derive(Debug)]
pub struct PhaseMarker {
    labels: [PhaseLabel; PHASE_LIMIT],
    started: usize,
    attempted: usize,
}

impl PhaseMarker {
    pub(crate) const fn new(initial: PhaseLabel) -> Self {
        Self {
            labels: [initial; PHASE_LIMIT],
            started: 1,
            attempted: 1,
        }
    }

    /// Ends the current phase and starts one named `label`.
    pub fn begin(&mut self, label: PhaseLabel) {
        self.attempted = self.attempted.saturating_add(1);
        let index = self.started;
        let Some(slot) = self.labels.get_mut(index) else {
            return;
        };
        *slot = label;
        self.started = self.started.saturating_add(1);
        event_log::record(AllocationEvent::PhaseStarted { phase: index }.encode());
    }

    /// The labels of the started phases, in order, or the refusal when the
    /// operation attempted more than the limit.
    pub(crate) fn labels(&self) -> Result<&[PhaseLabel], crate::MeterRefusal> {
        if self.attempted > PHASE_LIMIT {
            return Err(crate::MeterRefusal::PhaseLimitExceeded {
                limit: PHASE_LIMIT,
                attempted: self.attempted,
            });
        }
        Ok(self.labels.get(..self.started).unwrap_or(&[]))
    }
}

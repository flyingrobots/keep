//! Refusal laws at the meter's public boundary.
//!
//! Subject: oracle calibration of the meter. Oracle: the specified refusals
//! in `README.md`, invariant 5 (class 1). Each law asserts the exact typed
//! failure, with its expected and observed counts.
//!
//! The two analysis refusals that need an impossible-to-stage allocator
//! history (`InconsistentFree`, `UnrecordedFree`) are laws over synthetic
//! logs beside the analysis, in `src/survival_analysis.rs`.
//!
//! Size class: small.

use working_memory_meter::{EventCapacity, MeterRefusal, PhaseLabel, measure};

const INITIAL: PhaseLabel = PhaseLabel::new("initial");
const LATER: PhaseLabel = PhaseLabel::new("later");

#[test]
fn a_zero_event_capacity_is_refused() {
    assert_eq!(
        EventCapacity::new(0),
        Err(MeterRefusal::CapacityOutOfRange {
            requested: 0,
            maximum: EventCapacity::MAXIMUM,
        })
    );
}

#[test]
fn a_capacity_above_the_maximum_is_refused() {
    let requested = EventCapacity::MAXIMUM.saturating_add(1);

    assert_eq!(
        EventCapacity::new(requested),
        Err(MeterRefusal::CapacityOutOfRange {
            requested,
            maximum: EventCapacity::MAXIMUM,
        })
    );
}

#[test]
fn the_maximum_capacity_is_admitted() {
    assert_eq!(
        EventCapacity::new(EventCapacity::MAXIMUM).map(EventCapacity::events),
        Ok(EventCapacity::MAXIMUM)
    );
}

#[test]
fn starting_more_phases_than_the_limit_refuses() -> Result<(), MeterRefusal> {
    // The initial phase plus sixteen started ones: seventeen attempted.
    let refused = measure(EventCapacity::new(64)?, INITIAL, |phases| {
        for _ in 0..16 {
            phases.begin(LATER);
        }
    });

    assert_eq!(
        refused.map(|measured| measured.into_parts().1),
        Err(MeterRefusal::PhaseLimitExceeded {
            limit: 16,
            attempted: 17,
        })
    );
    Ok(())
}

#[test]
fn sixteen_phases_are_admitted() -> Result<(), MeterRefusal> {
    let measured = measure(EventCapacity::new(64)?, INITIAL, |phases| {
        for _ in 0..15 {
            phases.begin(LATER);
        }
    })?;

    assert_eq!(measured.report().phases().len(), 16);
    Ok(())
}

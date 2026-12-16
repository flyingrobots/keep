//! This module owns turning a recorded log into a report.
//!
//! RED STUB: a deliberately wrong meter for calibration. It is the
//! allocation-counter metric this crate replaces: a running byte counter
//! that credits every free (including blocks that existed before the
//! operation), treats a reallocation as an in-place size change, and
//! reports peak minus retained as the transient.

use crate::allocation_event::AllocationEvent;
use crate::working_memory_report::{EventIndex, PhaseRow};
use crate::{MeterRefusal, PhaseLabel, WorkingMemoryReport};

pub(crate) fn analyse(
    events: &[AllocationEvent],
    labels: &[PhaseLabel],
) -> Result<WorkingMemoryReport, MeterRefusal> {
    let mut current: i128 = 0;
    let mut peak: i128 = 0;
    for event in events {
        let delta = match *event {
            AllocationEvent::Allocated { size, .. } => signed(size)?,
            AllocationEvent::Freed { size, .. } => signed(size)?
                .checked_neg()
                .ok_or(MeterRefusal::ByteCountOverflow)?,
            AllocationEvent::Reallocated {
                old_size, new_size, ..
            } => signed(new_size)?
                .checked_sub(signed(old_size)?)
                .ok_or(MeterRefusal::ByteCountOverflow)?,
            AllocationEvent::PhaseStarted { .. } => 0,
        };
        current = current
            .checked_add(delta)
            .ok_or(MeterRefusal::ByteCountOverflow)?;
        peak = peak.max(current);
    }
    let retained = usize::try_from(current.max(0)).map_err(|_| MeterRefusal::ByteCountOverflow)?;
    let live_high_water = usize::try_from(peak).map_err(|_| MeterRefusal::ByteCountOverflow)?;
    let working_high_water = usize::try_from(
        peak.checked_sub(current)
            .ok_or(MeterRefusal::ByteCountOverflow)?,
    )
    .map_err(|_| MeterRefusal::ByteCountOverflow)?;
    let phases = labels
        .first()
        .map(|label| PhaseRow {
            label: *label,
            first_event: EventIndex::new(0),
            working_high_water,
            retained,
        })
        .into_iter()
        .collect();
    Ok(WorkingMemoryReport {
        working_high_water,
        high_water_event: None,
        composition: Vec::new(),
        retained,
        live_high_water,
        preexisting_freed: 0,
        events: events.len(),
        phases,
    })
}

fn signed(size: usize) -> Result<i128, MeterRefusal> {
    i128::try_from(size).map_err(|_| MeterRefusal::ByteCountOverflow)
}

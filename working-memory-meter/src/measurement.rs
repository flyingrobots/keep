//! This module owns one measurement session: admission, recording and the
//! hand-off of the recorded log to analysis.

use std::cell::Cell;
use std::sync::{Mutex, PoisonError};

use crate::allocation_event::AllocationEvent;
use crate::event_log::{Publication, Slot};
use crate::survival_analysis::analyse;
use crate::{EventCapacity, MeterRefusal, PhaseLabel, PhaseMarker, WorkingMemoryReport};

/// Serializes measurements across threads: the log is process-wide.
pub(super) static SESSION: Mutex<()> = Mutex::new(());

thread_local! {
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

/// An operation's output together with what the meter observed.
#[derive(Debug)]
#[must_use]
pub struct Measured<T> {
    output: T,
    report: WorkingMemoryReport,
}

impl<T> Measured<T> {
    /// The operation's output.
    pub const fn output(&self) -> &T {
        &self.output
    }

    /// The meter's report.
    pub const fn report(&self) -> &WorkingMemoryReport {
        &self.report
    }

    /// Separates the output from the report.
    pub fn into_parts(self) -> (T, WorkingMemoryReport) {
        (self.output, self.report)
    }
}

/// Clears the nesting flag however the measurement ends.
struct NestingGuard;

impl NestingGuard {
    fn enter() -> Result<Self, MeterRefusal> {
        if MEASURING.replace(true) {
            return Err(MeterRefusal::NestedMeasurement);
        }
        Ok(Self)
    }
}

impl Drop for NestingGuard {
    fn drop(&mut self) {
        MEASURING.set(false);
    }
}

/// Runs `operation` on the calling thread and reports its working memory.
///
/// Only heap events made by the calling thread while `operation` runs are
/// recorded; other threads, including threads `operation` spawns, are not.
/// Measurements from different threads run one at a time: a second caller
/// blocks until the first finishes. The event log of `capacity` events is
/// allocated before recording starts and freed after it stops, so neither
/// appears in the figures. Analysis after recording allocates in
/// proportion to the number of events.
///
/// # Errors
///
/// - [`MeterRefusal::NestedMeasurement`] when called inside a measured
///   operation on the same thread; `operation` does not run.
/// - [`MeterRefusal::LogAllocationFailed`] when the log cannot be allocated;
///   `operation` does not run.
/// - [`MeterRefusal::LogCapacityExceeded`] when `operation` recorded more
///   events than `capacity`; its output is dropped.
/// - [`MeterRefusal::PhaseLimitExceeded`] when `operation` started more
///   phases than a measurement admits.
/// - [`MeterRefusal::UnrecordedFree`] when a block the operation allocated
///   was freed on another thread and its address reused.
/// - [`MeterRefusal::InconsistentFree`],
///   [`MeterRefusal::UndecodableEvent`] and
///   [`MeterRefusal::ByteCountOverflow`] when the log cannot be analysed
///   exactly.
pub fn measure<T>(
    capacity: EventCapacity,
    initial: PhaseLabel,
    operation: impl FnOnce(&mut PhaseMarker) -> T,
) -> Result<Measured<T>, MeterRefusal> {
    let _nesting = NestingGuard::enter()?;
    let _session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
    let slots = allocate_log(capacity)?;
    let mut marker = PhaseMarker::new(initial);
    let (output, events) = {
        let publication = Publication::new(&slots);
        let output = publication.record(|| operation(&mut marker));
        let attempted = publication.attempted();
        (output, recorded_events(&publication, attempted)?)
    };
    drop(slots);
    let report = analyse(&events, marker.labels()?)?;
    Ok(Measured { output, report })
}

fn allocate_log(capacity: EventCapacity) -> Result<Vec<Slot>, MeterRefusal> {
    let events = capacity.events();
    let mut slots = Vec::new();
    slots
        .try_reserve_exact(events)
        .map_err(|_| MeterRefusal::LogAllocationFailed { capacity: events })?;
    slots.resize_with(events, Slot::empty);
    Ok(slots)
}

fn recorded_events(
    publication: &Publication<'_>,
    attempted: usize,
) -> Result<Vec<AllocationEvent>, MeterRefusal> {
    let slots = publication.slots();
    let recorded = slots
        .get(..attempted)
        .ok_or(MeterRefusal::LogCapacityExceeded {
            capacity: slots.len(),
            attempted,
        })?;
    // Every slot below `attempted` was written by exactly one event. An
    // undecodable one would mean a lost write, so it refuses.
    recorded
        .iter()
        .enumerate()
        .map(|(event, slot)| {
            AllocationEvent::decode(slot.words()).ok_or(MeterRefusal::UndecodableEvent { event })
        })
        .collect()
}

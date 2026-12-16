//! This module owns the process-wide event log the allocator writes into.
//!
//! The log is a slice of [`Slot`]s owned by the measuring thread and
//! published here for the duration of one measurement. The allocator's hot
//! path appends to it without allocating, locking or calling user code. Only
//! the thread whose `RECORDING` flag is set appends, and at most one thread
//! has it set at a time (the measurement session lock serializes
//! measurements), so every slot has a single writer.

use std::cell::Cell;
use std::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

/// Words in one recorded event: a kind tag and up to four operands.
pub(super) const EVENT_WORDS: usize = 5;

/// One preallocated event record.
///
/// Atomic words make every store well defined even if the single-writer
/// invariant were broken; the invariant is still what makes the contents
/// meaningful.
pub(super) struct Slot([AtomicUsize; EVENT_WORDS]);

impl Slot {
    /// An unwritten slot.
    pub(super) const fn empty() -> Self {
        Self([const { AtomicUsize::new(0) }; EVENT_WORDS])
    }

    /// The words written into this slot.
    pub(super) fn words(&self) -> [usize; EVENT_WORDS] {
        self.0.each_ref().map(|word| word.load(Ordering::Acquire))
    }
}

static BASE: AtomicPtr<Slot> = AtomicPtr::new(ptr::null_mut());
static CAPACITY: AtomicUsize = AtomicUsize::new(0);
static ATTEMPTED: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    // Const-initialized and without a destructor, so access never allocates
    // and never registers a thread-exit hook.
    static RECORDING: Cell<bool> = const { Cell::new(false) };
}

/// Appends one event if the calling thread is recording.
///
/// Never allocates. An event past the capacity is counted and dropped; the
/// measurement then refuses with `LogCapacityExceeded` rather than report
/// figures computed from an incomplete log.
pub(super) fn record(words: [usize; EVENT_WORDS]) {
    if !RECORDING.try_with(Cell::get).unwrap_or(false) {
        return;
    }
    let Ok(index) = ATTEMPTED.fetch_update(Ordering::AcqRel, Ordering::Acquire, |attempted| {
        attempted.checked_add(1)
    }) else {
        // Saturated at usize::MAX, which exceeds every capacity: refused.
        return;
    };
    let base = BASE.load(Ordering::Acquire);
    if base.is_null() || index >= CAPACITY.load(Ordering::Acquire) {
        return;
    }
    // SAFETY: `base` and `CAPACITY` were published together by `Publication`
    // from a live `&[Slot]` of exactly that length, and are unpublished (base
    // set to null, recording stopped) before that borrow ends, so `base` is
    // valid for `CAPACITY` slots here and `index < CAPACITY` keeps the offset
    // in bounds of one allocation.
    let slot = unsafe { &*base.add(index) };
    for (cell, word) in slot.0.iter().zip(words) {
        cell.store(word, Ordering::Release);
    }
}

/// The publication of one measurement's log.
///
/// While it exists, `BASE` and `CAPACITY` describe `slots`. Dropping it stops
/// recording on this thread and unpublishes the log, so the borrow checker
/// guarantees the slots outlive every write through `BASE`.
pub(super) struct Publication<'log> {
    slots: &'log [Slot],
}

impl<'log> Publication<'log> {
    /// Publishes `slots` as the log and resets the attempted-event count.
    pub(super) fn new(slots: &'log [Slot]) -> Self {
        ATTEMPTED.store(0, Ordering::Release);
        CAPACITY.store(slots.len(), Ordering::Release);
        BASE.store(slots.as_ptr().cast_mut(), Ordering::Release);
        Self { slots }
    }

    /// Runs `operation` with recording enabled on this thread.
    #[expect(
        clippy::unused_self,
        reason = "the receiver proves the log is published while recording is on"
    )]
    pub(super) fn record<T>(&self, operation: impl FnOnce() -> T) -> T {
        RECORDING.set(true);
        let output = operation();
        RECORDING.set(false);
        output
    }

    /// Stops recording and returns the number of events the operation
    /// attempted to record, which may exceed the capacity.
    #[expect(
        clippy::unused_self,
        reason = "the count is meaningful only for the publication that reset it"
    )]
    pub(super) fn attempted(&self) -> usize {
        RECORDING.set(false);
        ATTEMPTED.load(Ordering::Acquire)
    }

    /// The published slots.
    pub(super) const fn slots(&self) -> &'log [Slot] {
        self.slots
    }
}

impl Drop for Publication<'_> {
    fn drop(&mut self) {
        // Also runs when the operation unwinds, so a panicking operation
        // cannot leave this thread recording into freed slots.
        RECORDING.set(false);
        BASE.store(ptr::null_mut(), Ordering::Release);
        CAPACITY.store(0, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use std::sync::PoisonError;
    use std::sync::atomic::Ordering;

    use super::{BASE, Publication, RECORDING, Slot};
    use crate::measurement::SESSION;

    /// Oracle: `README.md`, invariant 3 (class 1). After an operation
    /// unwinds out of a publication, this thread no longer records and the
    /// log is unpublished, so nothing can write into the freed slots.
    #[test]
    fn an_unwinding_operation_stops_recording_and_unpublishes_the_log() {
        // Hold the session lock like `measure` does: the log is process-wide.
        let _session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
        let slots = [Slot::empty(), Slot::empty(), Slot::empty(), Slot::empty()];

        let unwound = catch_unwind(AssertUnwindSafe(|| {
            let publication = Publication::new(&slots);
            // `resume_unwind` unwinds without running the panic hook.
            publication.record(|| resume_unwind(Box::new("operation unwound")));
        }));

        let recording = RECORDING.try_with(Cell::get);
        let published = !BASE.load(Ordering::Acquire).is_null();
        // Restore isolation before asserting, so a failing assertion cannot
        // itself record into slots that are about to be freed.
        RECORDING.set(false);
        BASE.store(std::ptr::null_mut(), Ordering::Release);

        assert!(unwound.is_err(), "the operation did not unwind");
        assert_eq!(recording, Ok(false));
        assert!(!published, "the log is still published");
    }
}

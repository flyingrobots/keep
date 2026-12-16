//! This module owns the meter's typed refusals.
//!
//! The meter never approximates. Every state in which a figure could be
//! wrong or incomplete is one of these variants instead of a number.

use std::error::Error;
use std::fmt;

/// Why a measurement produced no report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeterRefusal {
    /// The operation recorded more events than the log can hold, so some
    /// allocations or frees were not seen.
    LogCapacityExceeded {
        /// Events the log could hold.
        capacity: usize,
        /// Events the operation attempted to record.
        attempted: usize,
    },
    /// [`crate::measure`] was called while a measurement was already open on
    /// the same thread. The meter has one log, so it cannot nest.
    NestedMeasurement,
    /// The requested event capacity is zero or above
    /// [`crate::EventCapacity::MAXIMUM`].
    CapacityOutOfRange {
        /// Capacity requested.
        requested: usize,
        /// Largest admitted capacity.
        maximum: usize,
    },
    /// The event log could not be allocated before recording started.
    LogAllocationFailed {
        /// Events requested.
        capacity: usize,
    },
    /// The operation started more phases than a measurement admits.
    PhaseLimitExceeded {
        /// Phases a measurement admits, including the initial one.
        limit: usize,
        /// Phases the operation attempted to start.
        attempted: usize,
    },
    /// A byte total does not fit in `usize`.
    ByteCountOverflow,
    /// An allocation returned the address of a block the log still holds
    /// live, so that block was freed on a thread the meter does not record
    /// and the figures cannot be exact.
    UnrecordedFree {
        /// Index of the allocation event that reused the address.
        event: usize,
    },
    /// A log slot below the attempted count holds no event, so a write was
    /// lost.
    UndecodableEvent {
        /// Index of the slot in the log.
        event: usize,
    },
    /// A recorded free names a block of a size other than the one recorded
    /// when it was allocated, which a correct allocator client never does.
    InconsistentFree {
        /// Index of the offending event in the log.
        event: usize,
        /// Size recorded when the block was allocated.
        allocated: usize,
        /// Size recorded when it was freed.
        freed: usize,
    },
}

impl fmt::Display for MeterRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LogCapacityExceeded {
                capacity,
                attempted,
            } => write!(
                formatter,
                "the operation recorded {attempted} allocation events; the log holds {capacity}"
            ),
            Self::NestedMeasurement => {
                formatter.write_str("a measurement is already open on this thread")
            }
            Self::CapacityOutOfRange { requested, maximum } => write!(
                formatter,
                "an event capacity of {requested} is outside 1..={maximum}"
            ),
            Self::LogAllocationFailed { capacity } => write!(
                formatter,
                "an event log of {capacity} events could not be allocated"
            ),
            Self::PhaseLimitExceeded { limit, attempted } => write!(
                formatter,
                "the operation started {attempted} phases; a measurement admits {limit}"
            ),
            Self::ByteCountOverflow => formatter.write_str("a byte total does not fit in usize"),
            Self::UnrecordedFree { event } => write!(
                formatter,
                "event {event} reuses the address of a block freed on an unrecorded thread"
            ),
            Self::UndecodableEvent { event } => {
                write!(formatter, "log slot {event} holds no recorded event")
            }
            Self::InconsistentFree {
                event,
                allocated,
                freed,
            } => write!(
                formatter,
                "event {event} frees {freed} bytes of a block allocated with {allocated}"
            ),
        }
    }
}

impl Error for MeterRefusal {}

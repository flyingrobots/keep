//! This module owns the admitted size of one measurement's event log.

use crate::MeterRefusal;

/// The number of allocation events one measurement can record.
///
/// The log is allocated once, before recording starts, and never grows: an
/// operation that records more events is refused with
/// [`MeterRefusal::LogCapacityExceeded`]. One event occupies five machine
/// words (40 bytes on a 64-bit target), so [`EventCapacity::MAXIMUM`] is a
/// 160 MiB log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventCapacity(usize);

impl EventCapacity {
    /// The largest admitted capacity: 4,194,304 events.
    pub const MAXIMUM: usize = 4_194_304;

    /// Admits `events` as a log capacity.
    ///
    /// # Errors
    ///
    /// Returns [`MeterRefusal::CapacityOutOfRange`] when `events` is zero or
    /// above [`EventCapacity::MAXIMUM`].
    pub const fn new(events: usize) -> Result<Self, MeterRefusal> {
        if events == 0 || events > Self::MAXIMUM {
            return Err(MeterRefusal::CapacityOutOfRange {
                requested: events,
                maximum: Self::MAXIMUM,
            });
        }
        Ok(Self(events))
    }

    /// The admitted number of events.
    pub const fn events(self) -> usize {
        self.0
    }
}

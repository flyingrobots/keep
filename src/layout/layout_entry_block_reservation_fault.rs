//! Unit-test-only refusal of one entry-block reservation.
//!
//! This module owns the fault seam the builder's laws use to show that a
//! refused reservation is returned as a typed error instead of aborting. It
//! is compiled only into the library's unit-test build; elsewhere `check`
//! always admits. State is thread-local, so concurrently running tests do
//! not observe each other's faults.

use std::cell::Cell;
use std::collections::TryReserveError;

thread_local! {
    /// Reservations still to admit before the refused one; zero is disarmed.
    static COUNTDOWN: Cell<usize> = const { Cell::new(0) };
}

/// Refuses the `ordinal`-th reservation on this thread from now on (counting
/// from one), then disarms. Zero disarms.
pub(super) fn refuse_reservation(ordinal: usize) {
    COUNTDOWN.set(ordinal);
}

/// Admits a reservation, or refuses it when it is the armed one. The
/// refusal is a genuine allocator error: a capacity overflow.
pub(super) fn check() -> Result<(), TryReserveError> {
    match COUNTDOWN.get() {
        0 => Ok(()),
        1 => {
            COUNTDOWN.set(0);
            Vec::<u8>::new().try_reserve_exact(usize::MAX)
        }
        remaining => {
            COUNTDOWN.set(remaining.saturating_sub(1));
            Ok(())
        }
    }
}

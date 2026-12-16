//! Refusal of one entry-block reservation, armed only by unit tests.
//!
//! This module owns the fault seam the builder's laws use to show that a
//! refused reservation is returned as a typed error instead of aborting.
//! Outside the library's unit-test build `check` always admits and compiles
//! to nothing. In that build state is thread-local, so concurrently running
//! tests do not observe each other's faults.

use std::collections::TryReserveError;

/// Admits every reservation: nothing can arm a fault outside unit tests.
#[cfg(not(test))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "the unit-test build refuses through the same signature"
)]
#[inline]
pub(super) const fn check() -> Result<(), TryReserveError> {
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// Reservations still to admit before the refused one; zero is disarmed.
    static COUNTDOWN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Refuses the `ordinal`-th reservation on this thread from now on (counting
/// from one), then disarms. Zero disarms.
#[cfg(test)]
pub(super) fn refuse_reservation(ordinal: usize) {
    COUNTDOWN.set(ordinal);
}

/// Admits a reservation, or refuses it when it is the armed one. The
/// refusal is a genuine allocator error: a capacity overflow.
#[cfg(test)]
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

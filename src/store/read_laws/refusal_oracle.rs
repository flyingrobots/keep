//! This module owns the refusal oracle: how one adapter names the two
//! refusals the read laws require.

use std::fmt;

use crate::store::ContentReads;

/// How one adapter names the refusals the read laws require.
///
/// The port fixes the law ("a range past the end refuses"); each adapter
/// keeps its own error types, so only the adapter can say which of its
/// values is that refusal. A law fails when the adapter refuses with a
/// value its oracle does not recognise, so any other error is never
/// mistaken for the required refusal.
///
/// Both fields are plain function pointers and the struct is built by
/// naming them, so the two recognisers cannot be swapped even when an
/// adapter uses one error type for both operations.
///
/// An oracle that returns `true` for every error weakens the two refusal
/// laws to "some error was returned"; write each recogniser to match the
/// exact variant.
///
/// Function pointers foreclose two things: a recogniser cannot capture
/// state, and because the struct is built by naming every field, a third
/// recogniser would be a breaking change and would arrive with a new suite
/// version.
///
/// `Debug` prints the type name only: a function pointer's address is host
/// state.
pub struct RefusalOracle<C: ContentReads> {
    /// Whether a range read refused because the range ends past the blob.
    pub past_end: fn(&C::RangeError) -> bool,
    /// Whether a reconstruction refused because the blob is absent.
    pub absent: fn(&C::ReconstructionError) -> bool,
}

impl<C: ContentReads> Clone for RefusalOracle<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C: ContentReads> Copy for RefusalOracle<C> {}

impl<C: ContentReads> fmt::Debug for RefusalOracle<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RefusalOracle")
            .finish_non_exhaustive()
    }
}

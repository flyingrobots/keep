//! This module owns why the transfer writer refused a view's write.

use std::error::Error;
use std::fmt;

/// Why the writer a transfer hands to a view refused a write.
///
/// A `ContentReads` implementation emits into that writer. When the transfer
/// has stopped, the write returns an `io::Error` of kind `Other` with this
/// payload, so an implementation recovers it with `io::Error::get_ref` and
/// `downcast_ref` and can tell the transfer's stop from a failure of its own.
/// The caller of the transfer never receives this payload: the transfer
/// reports the recorded stop as `TransferError::Sink`, `Cancelled` or
/// `Accounting`, whatever the view returns.
///
/// The reason carries no evidence. The sink's own error and the applied
/// counts belong to the transfer's caller and reach it in `TransferError`.
///
/// This is evidence, not a capability: Keep never accepts one from a caller
/// as proof of anything, and a value's existence proves nothing about a store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum TransferStop {
    /// The sink refused this segment or the acknowledgement after it.
    Sink,
    /// The cancellation signal was raised before this segment.
    Cancelled,
    /// The segment or byte count would not be representable.
    Accounting,
    /// An earlier write already stopped the transfer; the sink was not asked.
    AlreadyStopped,
}

impl fmt::Display for TransferStop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "transfer stopped: {self:?}")
    }
}

impl Error for TransferStop {}

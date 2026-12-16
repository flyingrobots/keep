//! The bounded streaming write-through pipeline.
//!
//! `transfer_layout`, `transfer_blob`, `transfer_range`, and
//! `transfer_layout_range` move authenticated bytes from any `ContentReads`
//! view into a `TransferSink` as verified segments: each segment is the
//! read core's own borrowed slice of an immutable chunk, handed over
//! without a copy, applied exactly once in order, and acknowledged every
//! `TransferWindow` segments. A `CancellationSignal` is consulted before
//! every segment, and cancellation never upgrades partial output into a
//! receipt.
//!
//! `copy_layout` moves a blob between stores without buffering it: a
//! `TransferSource` streams the layout's chunks through a pull reader that
//! authenticates each chunk as it is served, and the destination's own
//! staging recomputes and checks the complete identity.
//!
//! This module is governed by the import-direction law and names no storage
//! adapter, so its laws that need a store that really stages and commits
//! live beside that store, in `src/adapters/reference/pipeline_law_tests.rs`.

mod cancellation;
mod copy;
mod error;
mod receipt;
mod sink;
mod transfer;
mod transfer_stop;
mod window;

pub use crate::store::{StreamConsumer, TransferSource, TransferSourceError};
pub use cancellation::{CancellationFlag, CancellationSignal, NeverCancelled};
pub use copy::{CopyError, CopyReceipt, copy_layout};
pub use error::TransferError;
pub use receipt::TransferReceipt;
pub use sink::{TransferSegment, TransferSink, WriteSink, WriteSinkError};
pub use transfer::{
    TransferBounds, transfer_blob, transfer_layout, transfer_layout_range, transfer_range,
};
pub use transfer_stop::TransferStop;
pub use window::TransferWindow;

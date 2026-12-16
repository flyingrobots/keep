//! Survival-filtered working-memory meter for Keep's allocation laws.
//!
//! This dev-only crate owns one measurement: the heap working memory of an
//! operation. Working memory at a moment is the sum of the sizes of blocks
//! the operation allocated that are live at that moment and freed before the
//! operation returns. The working high water is its maximum. Retained bytes
//! are the blocks allocated during the operation and still live when it
//! returns. A buffer freed early and a buffer overlapping the peak are both
//! visible, and retained blocks are never subtracted from the transient,
//! which are the two blind spots of the peak-minus-retained metric.
//!
//! Linking this crate installs [`MeteredAllocator`] as the process's global
//! allocator. A binary has exactly one global allocator, so a test binary
//! that links this crate cannot also link `allocation-counter`; the linker
//! refuses the pair. Measure with [`measure`].
//!
//! The crate is Keep's second unsafe boundary, after
//! `repository-process-spawn`. A `GlobalAlloc` implementation is unsafe by
//! definition. `rationale.md` beside this crate's manifest records the
//! decision, and `README.md` states the invariants each `unsafe` block
//! relies on.

#![allow(
    unsafe_code,
    reason = "this dedicated dev-only crate owns the reviewed GlobalAlloc wrapper and its event log"
)]
#![deny(unsafe_op_in_unsafe_fn)]

mod allocation_event;
mod event_capacity;
mod event_log;
mod measurement;
mod meter_refusal;
mod metered_allocator;
mod phase_marker;
mod survival_analysis;
mod working_memory_report;

pub use event_capacity::EventCapacity;
pub use measurement::{Measured, measure};
pub use meter_refusal::MeterRefusal;
pub use metered_allocator::MeteredAllocator;
pub use phase_marker::{PhaseLabel, PhaseMarker};
pub use working_memory_report::{EventIndex, PhaseRow, WorkingMemoryReport};

/// The process-wide allocator every binary linking this crate uses.
#[global_allocator]
static GLOBAL: MeteredAllocator = MeteredAllocator::new();

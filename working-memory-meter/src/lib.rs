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
//! that uses this crate cannot also use `allocation-counter`: the compiler
//! refuses the pair ("the `#[global_allocator]` in `allocation_counter`
//! conflicts with global allocator in: `working_memory_meter`"). A crate
//! listed as a dependency but never named is not linked, so the two can be
//! dev-dependencies of one package as long as each test binary names only
//! one. Measure with [`measure`]:
//!
//! ```
//! use std::hint::black_box;
//! use working_memory_meter::{EventCapacity, PhaseLabel, measure};
//!
//! let measured = measure(EventCapacity::new(64)?, PhaseLabel::new("example"), |_| {
//!     drop(black_box(Vec::<u8>::with_capacity(4_096)));
//!     black_box(Vec::<u8>::with_capacity(512))
//! })?;
//! assert_eq!(measured.report().working_high_water(), 4_096);
//! assert_eq!(measured.report().retained(), 512);
//! # Ok::<(), working_memory_meter::MeterRefusal>(())
//! ```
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

#[allow(
    clippy::redundant_pub_crate,
    reason = "the allocator, the log and analysis share the event vocabulary"
)]
mod allocation_event;
mod event_capacity;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the allocator writes and the measurement session reads this log"
)]
mod event_log;
#[allow(
    clippy::redundant_pub_crate,
    reason = "analysis replays block lifetimes through this module"
)]
mod live_blocks;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the log's unwind law holds the measurement session lock"
)]
mod measurement;
mod meter_refusal;
mod metered_allocator;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the measurement session reads the marker's labels and limit"
)]
mod phase_marker;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the measurement session hands its log to this analysis"
)]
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

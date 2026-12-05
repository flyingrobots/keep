//! This module owns the test-build observation of segment record decoding work.
//!
//! Catalog admission promises that each referenced segment is scanned once
//! (`KEEP-CATALOG-004`). Admission is pure computation over borrowed bytes, so
//! no port, artifact, or return value exposes how much scanning it performed.
//! This meter is the one observation seam for that promise: the record decoder
//! reports every top-level record it completes, and a law reads the total for
//! one operation. The module is compiled only under `cfg(test)`; release and
//! debug library builds contain neither the meter nor its call, so behavior,
//! formats, and public API are unchanged.
//!
//! The total is thread-local. Admission is synchronous, so one test thread
//! observes exactly the decoding its own operation performed, independent of
//! other tests running in parallel.

use std::cell::Cell;

/// Top-level segment records decoded, and the complete record bytes they span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SegmentScanWork {
    records: u64,
    record_bytes: u64,
}

impl SegmentScanWork {
    pub(super) const fn new(records: u64, record_bytes: u64) -> Self {
        Self {
            records,
            record_bytes,
        }
    }
}

thread_local! {
    static OBSERVED: Cell<SegmentScanWork> = const { Cell::new(SegmentScanWork::new(0, 0)) };
}

/// Adds one completely decoded top-level record of `host_length` bytes.
///
/// Saturates instead of wrapping so an impossible total stays visibly wrong.
#[expect(
    dead_code,
    reason = "the record decoder reports here once the scan-cost laws are observed RED"
)]
pub(super) fn record_decoded(host_length: usize) {
    let length = u64::try_from(host_length).unwrap_or(u64::MAX);
    let before = OBSERVED.get();
    OBSERVED.set(SegmentScanWork::new(
        before.records.saturating_add(1),
        before.record_bytes.saturating_add(length),
    ));
}

/// Runs `operation` and returns the record decoding it performed on this thread.
pub(super) fn measure<T>(operation: impl FnOnce() -> T) -> (T, SegmentScanWork) {
    OBSERVED.set(SegmentScanWork::default());
    let outcome = operation();
    (outcome, OBSERVED.replace(SegmentScanWork::default()))
}

//! This module owns the test-build observation of segment record decoding work.
//!
//! Catalog admission promises that each referenced segment is scanned once
//! (`KEEP-CATALOG-004`). Admission is pure computation over borrowed bytes, so
//! no port, artifact, or return value exposes how much scanning it performed.
//! This meter is the one observation seam for that promise: the record decoder
//! reports every top-level record it completes, and a law reads which records
//! one operation decoded. The module is compiled only under `cfg(test)`, as is
//! the decoder's call, so no code compiled outside test builds changes.
//!
//! The observation is thread-local. Admission is synchronous, so one test
//! thread observes exactly the decoding its own operation performed,
//! independent of other tests running in parallel. Nothing is retained outside
//! [`measure`], so the allocation is bounded by the decoding of the one
//! measured operation.

use std::cell::RefCell;

use super::SegmentRecordIdentity;

/// One completed decode of a top-level segment record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ScannedRecord {
    identity: SegmentRecordIdentity,
    offset: u64,
    record_bytes: u64,
}

impl ScannedRecord {
    /// Names a record by logical identity, absolute offset in its segment,
    /// and complete record length.
    pub(super) const fn new(
        identity: SegmentRecordIdentity,
        offset: u64,
        record_bytes: u64,
    ) -> Self {
        Self {
            identity,
            offset,
            record_bytes,
        }
    }
}

thread_local! {
    static OBSERVED: RefCell<Option<Vec<ScannedRecord>>> = const { RefCell::new(None) };
}

/// Notes one completely decoded top-level record while a measurement is open.
///
/// A length the host cannot widen saturates, so it stays visibly wrong.
pub(super) fn record_decoded(identity: SegmentRecordIdentity, offset: u64, host_length: usize) {
    let record_bytes = u64::try_from(host_length).unwrap_or(u64::MAX);
    OBSERVED.with_borrow_mut(|observed| {
        if let Some(scanned) = observed {
            scanned.push(ScannedRecord::new(identity, offset, record_bytes));
        }
    });
}

/// Runs `operation` and returns every record decode it performed on this
/// thread, one element per decode, sorted.
///
/// The result is a multiset: a record decoded twice appears twice. Decode
/// order is discarded because the order in which segments are scanned is not
/// part of the promise.
pub(super) fn measure<T>(operation: impl FnOnce() -> T) -> (T, Vec<ScannedRecord>) {
    OBSERVED.set(Some(Vec::new()));
    let outcome = operation();
    let mut scanned = OBSERVED.take().unwrap_or_default();
    scanned.sort_unstable();
    (outcome, scanned)
}

//! This module owns the byte order of one canonical version-1 flat-layout
//! record before its checksum: the header, then each entry.
//!
//! The materialized encoder and the streaming identity hasher both emit
//! through these functions, so they cannot disagree about which bytes the
//! record contains. Emission is infallible and allocation-free; every
//! checked conversion happens once, in [`LayoutRecordPlan::of`], before any
//! byte is emitted.

use super::LayoutEncodeError;
use super::layout_record_format::{
    CHECKSUM_ALGORITHM, CHECKSUM_LENGTH, CHUNK_HASH_ALGORITHM, CHUNK_IDENTITY_VERSION,
    ENTRY_LENGTH, FLAGS, FORMAT_VERSION, HEADER_LENGTH, LAYOUT_CODEC, MAGIC,
    PROFILE_HASH_ALGORITHM, PROFILE_IDENTITY_VERSION, RESERVED, record_length,
};
use crate::layout::{AdmittedLayout, LayoutEntry, LayoutRecordLength};

/// Destination of emitted canonical record bytes.
///
/// Two sinks exist: a `Vec<u8>` that materializes the record, and the
/// identity hasher that feeds the checksum and identity states.
pub(super) trait LayoutRecordSink {
    /// Accepts the next bytes of the record, in record order.
    fn accept(&mut self, bytes: &[u8]);
}

impl LayoutRecordSink for Vec<u8> {
    fn accept(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes);
    }
}

/// Checked wire counts for one layout's record, computed before emission.
#[derive(Clone, Copy, Debug)]
pub(super) struct LayoutRecordPlan {
    entry_count: u32,
    record_length: LayoutRecordLength,
    checksum_input_length: u64,
}

impl LayoutRecordPlan {
    /// Checks that `layout`'s entry count and record length fit the grammar.
    pub(super) fn of(layout: &AdmittedLayout) -> Result<Self, LayoutEncodeError> {
        let observed = layout.entry_view().len();
        let entry_count = u32::try_from(observed)
            .map_err(|source| LayoutEncodeError::EntryCountOutOfRange { observed, source })?;
        let record_length = record_length(entry_count)
            .ok_or(LayoutEncodeError::RecordLengthOutOfRange { entry_count })?;
        let checksum_input_length = record_length
            .get()
            .checked_sub(CHECKSUM_LENGTH)
            .ok_or(LayoutEncodeError::RecordLengthOutOfRange { entry_count })?;
        Ok(Self {
            entry_count,
            record_length,
            checksum_input_length,
        })
    }

    /// Returns the complete record length, checksum included.
    pub(super) const fn record_length(self) -> LayoutRecordLength {
        self.record_length
    }

    /// Returns the length of the header and entries the checksum covers.
    pub(super) const fn checksum_input_length(self) -> u64 {
        self.checksum_input_length
    }
}

/// Emits the header and then every entry, in canonical order.
pub(super) fn emit_record_body(
    sink: &mut impl LayoutRecordSink,
    layout: &AdmittedLayout,
    plan: LayoutRecordPlan,
) {
    emit_header(sink, layout, plan);
    for entry in layout.entry_view() {
        emit_entry(sink, entry);
    }
}

/// Emits the fixed 144-byte header.
pub(super) fn emit_header(
    sink: &mut impl LayoutRecordSink,
    layout: &AdmittedLayout,
    plan: LayoutRecordPlan,
) {
    sink.accept(&MAGIC);
    sink.accept(&FORMAT_VERSION.to_be_bytes());
    sink.accept(&LAYOUT_CODEC.to_be_bytes());
    sink.accept(&FLAGS.to_be_bytes());
    sink.accept(&HEADER_LENGTH.to_be_bytes());
    sink.accept(&ENTRY_LENGTH.to_be_bytes());
    sink.accept(&plan.record_length.get().to_be_bytes());
    sink.accept(&plan.entry_count.to_be_bytes());
    sink.accept(&[CHECKSUM_ALGORITHM]);
    sink.accept(&[CHUNK_HASH_ALGORITHM]);
    sink.accept(&CHUNK_IDENTITY_VERSION.to_be_bytes());
    sink.accept(&layout.target().encode_binary());
    sink.accept(&PROFILE_IDENTITY_VERSION.to_be_bytes());
    sink.accept(&[PROFILE_HASH_ALGORITHM]);
    sink.accept(layout.profile().id().digest());
    sink.accept(&RESERVED);
}

/// Emits one 44-byte entry: offset, chunk length, chunk digest.
pub(super) fn emit_entry(sink: &mut impl LayoutRecordSink, entry: LayoutEntry) {
    sink.accept(&entry.offset().get().to_be_bytes());
    sink.accept(&entry.chunk_id().length().get().to_be_bytes());
    sink.accept(entry.chunk_id().digest());
}

/// Refuses when the emitted byte count differs from the checked plan.
pub(super) fn verify_emitted_length(
    observed: usize,
    expected: LayoutRecordLength,
) -> Result<(), LayoutEncodeError> {
    if usize::try_from(expected.get()) == Ok(observed) {
        return Ok(());
    }
    Err(LayoutEncodeError::InvariantLength {
        expected: expected.get(),
        observed,
    })
}

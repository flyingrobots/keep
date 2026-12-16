//! This module owns deriving one admitted layout's canonical identity by
//! streaming its record bytes, without materializing the record.
//!
//! The identity is BLAKE3 over the identity prefix, the complete canonical
//! record `P` (header, entries, checksum) and the record length. The record
//! is emitted once, through the shared emitter, into two states at the same
//! time: the checksum state and the identity state. When the body ends, the
//! checksum state is finished and its 32 bytes are fed to the identity
//! state, which then completes `P`. BLAKE3's incremental update hashes the
//! concatenation of its inputs, so the result equals hashing the
//! materialized record. Memory is two fixed-size BLAKE3 states on the stack:
//! no heap allocation, independent of the entry count.

use super::LayoutEncodeError;
use super::layout_record_emitter::{
    LayoutRecordPlan, LayoutRecordSink, emit_record_body, verify_emitted_length,
};
use super::layout_record_format::{
    checksum_state, finish_checksum, finish_layout_id, layout_id_state,
};
use crate::layout::{AdmittedLayout, LayoutId};

/// Returns the canonical identity of `layout`'s version-1 record.
///
/// Allocates nothing and performs no I/O; time is linear in the entry count.
pub(super) fn layout_id_of(layout: &AdmittedLayout) -> Result<LayoutId, LayoutEncodeError> {
    let plan = LayoutRecordPlan::of(layout)?;
    let mut sink = LayoutIdentitySink::new();
    emit_record_body(&mut sink, layout, plan);
    sink.finish(plan)
}

impl AdmittedLayout {
    /// Returns this layout's canonical identity without materializing its
    /// record. Equal to `self.encode_record()?.id()`.
    #[allow(
        clippy::redundant_pub_crate,
        reason = "the reference store derives staged identities through this crate-private operation"
    )]
    pub(crate) fn canonical_layout_id(&self) -> Result<LayoutId, LayoutEncodeError> {
        layout_id_of(self)
    }
}

/// The streaming sink: record bytes feed both hash states as they arrive.
pub(super) struct LayoutIdentitySink {
    checksum: blake3::Hasher,
    identity: blake3::Hasher,
    emitted: usize,
}

impl LayoutIdentitySink {
    pub(super) fn new() -> Self {
        Self {
            checksum: checksum_state(),
            identity: layout_id_state(),
            emitted: 0,
        }
    }

    /// Completes the checksum, feeds it to the identity, and returns the id.
    ///
    /// Refuses with [`LayoutEncodeError::InvariantLength`] when the emitted
    /// byte count differs from the plan.
    pub(super) fn finish(mut self, plan: LayoutRecordPlan) -> Result<LayoutId, LayoutEncodeError> {
        let checksum = finish_checksum(self.checksum, plan.checksum_input_length());
        self.identity.update(&checksum);
        self.emitted = self.emitted.saturating_add(checksum.len());
        verify_emitted_length(self.emitted, plan.record_length())?;
        Ok(finish_layout_id(self.identity, plan.record_length()))
    }
}

impl LayoutRecordSink for LayoutIdentitySink {
    fn accept(&mut self, bytes: &[u8]) {
        self.checksum.update(bytes);
        self.identity.update(bytes);
        self.emitted = self.emitted.saturating_add(bytes.len());
    }
}

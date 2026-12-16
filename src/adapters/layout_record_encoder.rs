//! Canonical version-1 flat-layout record encoder.
//!
//! This module owns materializing the complete record bytes. Field order is
//! owned by the emitter, shared with the streaming identity hasher.

use super::layout_record_emitter::{LayoutRecordPlan, emit_record_body, verify_emitted_length};
use super::layout_record_format::{calculate_layout_id, record_checksum};
use super::{CanonicalLayoutRecord, LayoutEncodeError};
use crate::layout::AdmittedLayout;

pub(super) fn encode_layout(
    layout: &AdmittedLayout,
) -> Result<CanonicalLayoutRecord, LayoutEncodeError> {
    let plan = LayoutRecordPlan::of(layout)?;
    let record_length = plan.record_length();
    let capacity = usize::try_from(record_length.get()).map_err(|source| {
        LayoutEncodeError::HostLengthOutOfRange {
            observed: record_length.get(),
            source,
        }
    })?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(capacity)
        .map_err(|source| LayoutEncodeError::Allocation {
            requested: capacity,
            source,
        })?;
    emit_record_body(&mut bytes, layout, plan);
    let checksum = record_checksum(&bytes, plan.checksum_input_length());
    bytes.extend_from_slice(&checksum);
    verify_emitted_length(bytes.len(), record_length)?;
    let id = calculate_layout_id(&bytes, record_length);
    Ok(CanonicalLayoutRecord::from_parts(bytes, id))
}

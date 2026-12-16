//! This module owns deriving one admitted layout's canonical identity.

use super::LayoutEncodeError;
use crate::layout::{AdmittedLayout, LayoutId};

/// Returns the canonical identity of `layout`'s version-1 record.
pub(super) fn layout_id_of(layout: &AdmittedLayout) -> Result<LayoutId, LayoutEncodeError> {
    Ok(layout.encode_record()?.id())
}

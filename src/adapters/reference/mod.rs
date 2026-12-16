//! Capacity-bounded, non-durable reference storage adapter.
//!
//! This adapter deliberately materializes stored chunk bytes in memory. Its
//! capacity is explicit, staged work is invisible until commit, and no API
//! makes a retention, crash-recovery, or durability claim.
//!
//! As a descendant of `adapters`, this module can name what the other
//! adapters keep private to that layer: every `pub(super)` item of an adapter
//! child and every `pub(in crate::adapters)` item, including trusted
//! constructors and the layout identity derivation `calculate_layout_id`. It
//! uses none of them: it names only the `crate::` paths that were open to it
//! before it moved here. Using one would be a deliberate change that needs review,
//! not a consequence of where the module lives.

mod blob_layout_index;
mod capacity;
mod chunk_index;
mod chunk_source;
mod chunk_staging;
mod ingestion;
mod ingestion_error;
#[cfg(test)]
mod layout_selection_law_tests;
#[cfg(test)]
mod lookup_cost_law_tests;
mod ordered_node_tree;
#[cfg(test)]
mod pipeline_law_tests;
mod port;
#[cfg(test)]
mod port_law_tests;
mod publish_error;
mod published_blob;
mod range_read;
mod reconstruction;
mod staged_blob;
mod store;
mod transfer_source;

pub use capacity::ReferenceStoreCapacity;
pub use ingestion_error::{IngestionAllocation, IngestionError};
pub use port::ReferenceStagedContent;
pub use publish_error::PublishError;
pub use published_blob::PublishedBlob;
pub use staged_blob::StagedBlob;
pub use store::ReferenceStore;

use crate::{RangeReadError, RangeReadReceipt, ReconstructionError, ReconstructionReceipt};

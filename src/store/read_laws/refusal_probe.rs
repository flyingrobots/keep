//! This module owns the name of the refused read a law made to probe a
//! refusal.

use crate::{BlobId, ByteRange};

/// The read a law expected the adapter to refuse.
///
/// `ranges_exactly` and `absence_refuses` each make one such read as their last
/// step; `reconstructs_exactly` makes none.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefusalProbe {
    /// The last step of `ranges_exactly`: `read_range` for the one-byte
    /// range that starts at the end of the content.
    #[non_exhaustive]
    PastEndRange {
        /// The range the law asked for.
        requested: ByteRange,
    },
    /// The last step of `absence_refuses`: `reconstruct` of the absent
    /// blob.
    #[non_exhaustive]
    AbsentBlob {
        /// The absent blob the law asked for.
        target: BlobId,
    },
}

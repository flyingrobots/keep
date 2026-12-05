//! This module owns exact chunk authentication through an immutable semantic source.

use std::error::Error;
use std::fmt;

use crate::{ChunkHashError, ChunkId, LayoutEntry, LayoutId};

/// One admitted view's exact chunk lookup: the reference store's in-memory
/// map, or a durable snapshot's fenced catalog. Every read core hashes what
/// the source returns before trusting it.
/// Implementations must expose immutable bytes for the entire read operation:
/// emission deliberately reuses the verification pass without rehashing.
pub(crate) trait ChunkSource {
    /// The exact bytes stored under `identity`, if the view holds them.
    fn chunk(&self, identity: ChunkId) -> Option<&[u8]>;

    /// Records that `identity` was hashed, for laws over the hashing pass.
    fn note_chunk_hash(&self, identity: ChunkId) {
        let _ = identity;
    }
}

pub(super) fn verified_chunk<S: ChunkSource + ?Sized>(
    store: &S,
    layout_id: LayoutId,
    index: usize,
    entry: LayoutEntry,
) -> Result<&[u8], ChunkVerificationError> {
    let expected = entry.chunk_id();
    let bytes = ChunkSource::chunk(store, expected).ok_or(ChunkVerificationError::Missing {
        layout: layout_id,
        index,
        requested: expected,
    })?;
    store.note_chunk_hash(expected);
    let observed = ChunkId::hash_bytes(bytes).map_err(|source| ChunkVerificationError::Hash {
        layout: layout_id,
        index,
        expected,
        source,
    })?;
    if observed != expected {
        return Err(ChunkVerificationError::IdentityMismatch {
            layout: layout_id,
            index,
            expected,
            observed,
        });
    }
    Ok(bytes)
}

/// Why one chunk of a layout was not served: it is absent, could not be
/// hashed, or does not hash to the identity the layout names.
///
/// The reader a `TransferSource::stream_layout` consumer receives returns
/// this refusal as the payload of an `InvalidData` `io::Error`, so the
/// consumer recovers it with `io::Error::get_ref` and `downcast_ref`.
/// `stream_layout` returns the same refusal as a `TransferSourceError`, and
/// the reconstruction and range-read paths report it as their own errors
/// without an `io::Error`. Evidence is logical identity and the entry index,
/// never chunk bytes or a storage location.
///
/// This is evidence, not a capability: Keep never accepts one from a caller
/// as proof of anything, and a value's existence proves nothing about a store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ChunkVerificationError {
    /// The view holds no chunk under the identity the layout names.
    Missing {
        /// The layout being served.
        layout: LayoutId,
        /// The index of the layout entry that names the chunk.
        index: usize,
        /// The absent chunk.
        requested: ChunkId,
    },
    /// The chunk's bytes could not be hashed.
    Hash {
        /// The layout being served.
        layout: LayoutId,
        /// The index of the layout entry that names the chunk.
        index: usize,
        /// The identity the layout names.
        expected: ChunkId,
        /// The exact hashing failure.
        source: ChunkHashError,
    },
    /// The chunk's bytes do not hash to the identity the layout names.
    IdentityMismatch {
        /// The layout being served.
        layout: LayoutId,
        /// The index of the layout entry that names the chunk.
        index: usize,
        /// The identity the layout names.
        expected: ChunkId,
        /// The identity the bytes have.
        observed: ChunkId,
    },
}

impl fmt::Display for ChunkVerificationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing {
                index, requested, ..
            } => {
                write!(formatter, "chunk {index} is absent: {requested:?}")
            }
            Self::Hash { index, source, .. } => {
                write!(formatter, "chunk {index} hashing refused: {source}")
            }
            Self::IdentityMismatch {
                index,
                expected,
                observed,
                ..
            } => {
                write!(
                    formatter,
                    "chunk {index} identity differs: expected {expected:?}, observed {observed:?}"
                )
            }
        }
    }
}

impl Error for ChunkVerificationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Hash { source, .. } => Some(source),
            Self::Missing { .. } | Self::IdentityMismatch { .. } => None,
        }
    }
}

/// Fetches an already-authenticated immutable chunk for emission.
///
/// The verification pass hashed every selected chunk before the first byte
/// was written, and the in-memory view cannot change under `&self`, so the
/// emission pass looks the chunk up by identity and hashes nothing. A chunk
/// that vanished between the passes is impossible here; the arm exists so a
/// durable adapter that reuses this shape cannot forget it.
pub(super) fn emitted_chunk<S: ChunkSource + ?Sized>(
    store: &S,
    layout_id: LayoutId,
    index: usize,
    entry: LayoutEntry,
) -> Result<&[u8], ChunkVerificationError> {
    let expected = entry.chunk_id();
    ChunkSource::chunk(store, expected).ok_or(ChunkVerificationError::Missing {
        layout: layout_id,
        index,
        requested: expected,
    })
}

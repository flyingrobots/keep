//! One-pass bounded streaming ingestion into staged reference state.

use std::io::{ErrorKind, Read};

use crate::layout::LayoutAdmission;
use crate::{
    BlobHasher, BlobId, ChunkId, ChunkSpan, FastCdc, LayoutEntry, LayoutEntryLimit,
    LayoutValidationError, StagedByteLimit, StagingLimits,
};

use super::chunk_staging::ReferenceChunkStaging;
use super::ingestion_error::IngestionAllocation;
use super::{IngestionError, ReferenceStore, StagedBlob};

macro_rules! read_buffer_bytes {
    () => {
        8_192
    };
}

const READ_BUFFER_BYTES: usize = read_buffer_bytes!();
// This bound makes more than one detector boundary per read impossible.
const _: () = assert!(read_buffer_bytes!() <= FastCdc::MINIMUM_CHUNK_LENGTH.get());
macro_rules! maximum_chunk_bytes {
    () => {
        262_144
    };
}

const MAXIMUM_CHUNK_BYTES: usize = maximum_chunk_bytes!();
const _: () = assert!(maximum_chunk_bytes!() == FastCdc::MAXIMUM_CHUNK_LENGTH.get());

impl ReferenceStore {
    /// Fixed buffer and stream-state allowance for one staging invocation.
    ///
    /// Includes the 8 KiB read buffer, one maximum-length chunk buffer, and
    /// the stream state's detector, hasher, and bookkeeping. The value does
    /// not grow with source length. It excludes staged unique chunk payloads,
    /// map nodes, layout metadata, caller-owned input, and allocator overhead.
    /// Layout and map metadata are bounded separately by [`LayoutEntryLimit`].
    ///
    /// Staged payloads cannot exceed the store's remaining capacity: the
    /// adapter checks capacity before copying each new unique chunk. This
    /// allowance is a resource contract, not a promise of constant total
    /// memory or a measurement of process RSS.
    pub const STAGING_SCRATCH_LIMIT_BYTES: usize = READ_BUFFER_BYTES
        .saturating_add(MAXIMUM_CHUNK_BYTES)
        .saturating_add(std::mem::size_of::<StreamState>());

    /// Reads one logical stream into invisible, validated staged work.
    ///
    /// The streaming engine retains one fixed 8 KiB read buffer, one buffer
    /// bounded by [`FastCdc::MAXIMUM_CHUNK_LENGTH`], detector/hash state, and
    /// layout metadata bounded by `entry_limit`. Each detector span is admitted
    /// as a layout entry as soon as it is cut, straight into the entry list the
    /// returned layout retains; no separate span buffer is held. That list's
    /// growth, and its final compaction to exact length, are the only
    /// transient metadata proportional to the bounded entry count. Canonical layout identity is derived by streaming the canonical record
    /// bytes into its hash states, without allocating the record. The
    /// returned [`StagedBlob`] explicitly
    /// materializes new unique chunk bytes because this reference adapter is in
    /// memory, bounded by
    /// [`ReferenceStoreCapacity`](super::ReferenceStoreCapacity).
    ///
    /// This blocking operation performs caller-provided input I/O. Interrupted
    /// reads are retried. Empty and short reads are lawful; EOF is the only
    /// `Ok(0)` read.
    ///
    /// # Errors
    ///
    /// Returns [`IngestionError`] for source I/O, broken `Read` behavior,
    /// identity/chunking failure, bounded allocation or capacity refusal,
    /// conflicting existing bytes, layout admission, or canonical layout
    /// identity failure. No visible store state changes on failure.
    pub fn stage<R>(
        &self,
        source: &mut R,
        entry_limit: LayoutEntryLimit,
    ) -> Result<StagedBlob, IngestionError>
    where
        R: Read + ?Sized,
    {
        self.stage_bounded(source, StagingLimits::entries(entry_limit))
    }

    /// As [`Self::stage`], additionally refusing the read that would carry
    /// the accepted source past `limits.byte_limit()`.
    ///
    /// The check runs before the read's bytes are hashed, chunked, or
    /// staged, so no byte beyond the limit is materialized into staged work.
    /// The refused read itself was already copied into the fixed 8 KiB read
    /// buffer.
    ///
    /// # Errors
    ///
    /// As [`Self::stage`], plus [`IngestionError::ByteLimitExceeded`].
    pub fn stage_bounded<R>(
        &self,
        source: &mut R,
        limits: StagingLimits,
    ) -> Result<StagedBlob, IngestionError>
    where
        R: Read + ?Sized,
    {
        let mut staging = ReferenceChunkStaging::new(self);
        let (target, admission) = ingest_stream(source, &mut staging, limits)?;
        let layout = admission.finish(target).map_err(IngestionError::Layout)?;
        let layout_id = layout
            .canonical_layout_id()
            .map_err(IngestionError::LayoutEncoding)?;
        let (chunks, pending_bytes) = staging.into_parts();
        Ok(StagedBlob::new(layout, layout_id, chunks, pending_bytes))
    }

    /// Stages a stream only when its complete exact identity is `expected`.
    ///
    /// This performs the same bounded one-pass ingestion as
    /// [`ReferenceStore::stage`]. A mismatch returns both identities and drops
    /// all invisible staged bytes without mutating the store.
    ///
    /// # Errors
    ///
    /// Returns [`IngestionError::BlobIdentityMismatch`] when the complete
    /// staged stream names a different blob, or any failure documented by
    /// [`ReferenceStore::stage`].
    pub fn stage_expected<R>(
        &self,
        source: &mut R,
        expected: BlobId,
        entry_limit: LayoutEntryLimit,
    ) -> Result<StagedBlob, IngestionError>
    where
        R: Read + ?Sized,
    {
        let staged = self.stage(source, entry_limit)?;
        let observed = staged.target();
        if observed != expected {
            return Err(IngestionError::BlobIdentityMismatch { expected, observed });
        }
        Ok(staged)
    }
}

fn ingest_stream<R>(
    source: &mut R,
    staging: &mut ReferenceChunkStaging<'_>,
    limits: StagingLimits,
) -> Result<(crate::BlobId, LayoutAdmission), IngestionError>
where
    R: Read + ?Sized,
{
    let maximum = usize::try_from(FastCdc::MAXIMUM_CHUNK_LENGTH.get()).map_err(|_source| {
        IngestionError::StreamLengthOverflow {
            accepted: 0,
            incoming: usize::MAX,
        }
    })?;
    let mut chunk_buffer = Vec::new();
    chunk_buffer
        .try_reserve_exact(maximum)
        .map_err(|source| IngestionError::Allocation {
            target: IngestionAllocation::ChunkBuffer,
            requested: maximum,
            source,
        })?;
    let mut state = StreamState::new(chunk_buffer, limits);
    let mut read_buffer = [0_u8; READ_BUFFER_BYTES];
    loop {
        match source.read(&mut read_buffer) {
            Ok(0) => return state.finish(staging),
            Ok(observed) => {
                let bytes =
                    read_buffer
                        .get(..observed)
                        .ok_or(IngestionError::InvalidReadCount {
                            maximum: read_buffer.len(),
                            observed,
                        })?;
                state.accept(bytes, staging)?;
            }
            Err(source) if source.kind() == ErrorKind::Interrupted => {}
            Err(source) => return Err(IngestionError::Read { source }),
        }
    }
}

struct StreamState {
    detector: FastCdc,
    blob_hasher: BlobHasher,
    chunk_buffer: Vec<u8>,
    admission: LayoutAdmission,
    accepted: u64,
    byte_limit: StagedByteLimit,
}

impl StreamState {
    fn new(chunk_buffer: Vec<u8>, limits: StagingLimits) -> Self {
        Self {
            detector: FastCdc::new(),
            blob_hasher: BlobHasher::new(),
            chunk_buffer,
            admission: LayoutAdmission::new(
                crate::RegisteredStorageProfile::FAST_CDC_64K_V1,
                limits.entry_limit(),
            ),
            accepted: 0,
            byte_limit: limits.byte_limit(),
        }
    }

    fn accept(
        &mut self,
        bytes: &[u8],
        staging: &mut ReferenceChunkStaging<'_>,
    ) -> Result<(), IngestionError> {
        let next_accepted = checked_accepted(self.accepted, bytes.len())?;
        if next_accepted > self.byte_limit.get() {
            return Err(IngestionError::ByteLimitExceeded {
                limit: self.byte_limit,
                accepted: self.accepted,
                incoming: bytes.len(),
            });
        }
        self.blob_hasher
            .update(bytes)
            .map_err(IngestionError::BlobHash)?;
        let mut emission = FeedEmission::None;
        self.detector
            .feed(bytes, |span| emission.record(span))
            .map_err(IngestionError::Chunking)?;
        match emission {
            FeedEmission::None => self.chunk_buffer.extend_from_slice(bytes),
            FeedEmission::One(span) => self.accept_boundary(bytes, span, staging)?,
            FeedEmission::Multiple => {
                return Err(IngestionError::MultipleBoundaries {
                    feed_length: bytes.len(),
                });
            }
        }
        self.accepted = next_accepted;
        Ok(())
    }

    fn accept_boundary(
        &mut self,
        bytes: &[u8],
        span: ChunkSpan,
        staging: &mut ReferenceChunkStaging<'_>,
    ) -> Result<(), IngestionError> {
        let local = boundary_index(self.accepted, span, bytes.len())?;
        let prefix = bytes
            .get(..local)
            .ok_or_else(|| IngestionError::BoundaryOutOfRange {
                feed_start: self.accepted,
                boundary: span.end().get(),
                feed_length: bytes.len(),
            })?;
        let remainder = bytes
            .get(local..)
            .ok_or_else(|| IngestionError::BoundaryOutOfRange {
                feed_start: self.accepted,
                boundary: span.end().get(),
                feed_length: bytes.len(),
            })?;
        admit_entry(&mut self.admission, span)?;
        self.chunk_buffer.extend_from_slice(prefix);
        stage_exact_chunk(staging, span, &self.chunk_buffer)?;
        self.chunk_buffer.clear();
        self.chunk_buffer.extend_from_slice(remainder);
        Ok(())
    }

    fn finish(
        mut self,
        staging: &mut ReferenceChunkStaging<'_>,
    ) -> Result<(crate::BlobId, LayoutAdmission), IngestionError> {
        if let Some(span) = self.detector.finish().map_err(IngestionError::Chunking)? {
            admit_entry(&mut self.admission, span)?;
            stage_exact_chunk(staging, span, &self.chunk_buffer)?;
        }
        Ok((self.blob_hasher.finish(), self.admission))
    }
}

enum FeedEmission {
    None,
    One(ChunkSpan),
    Multiple,
}

impl FeedEmission {
    const fn record(&mut self, span: ChunkSpan) {
        *self = match self {
            Self::None => Self::One(span),
            Self::One(_) | Self::Multiple => Self::Multiple,
        };
    }
}

fn checked_accepted(accepted: u64, incoming: usize) -> Result<u64, IngestionError> {
    let incoming_u64 = u64::try_from(incoming)
        .map_err(|_source| IngestionError::StreamLengthOverflow { accepted, incoming })?;
    accepted
        .checked_add(incoming_u64)
        .ok_or(IngestionError::StreamLengthOverflow { accepted, incoming })
}

fn boundary_index(
    feed_start: u64,
    span: ChunkSpan,
    feed_length: usize,
) -> Result<usize, IngestionError> {
    let boundary = span.end().get();
    let local = boundary
        .checked_sub(feed_start)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value <= feed_length)
        .ok_or(IngestionError::BoundaryOutOfRange {
            feed_start,
            boundary,
            feed_length,
        })?;
    Ok(local)
}

fn stage_exact_chunk(
    staging: &mut ReferenceChunkStaging<'_>,
    span: ChunkSpan,
    bytes: &[u8],
) -> Result<(), IngestionError> {
    let observed = ChunkId::hash_bytes(bytes).map_err(IngestionError::ChunkHash)?;
    if observed != span.id() {
        return Err(IngestionError::ChunkIdentityMismatch {
            expected: span.id(),
            observed,
        });
    }
    staging.stage_chunk(span.id(), bytes)
}

/// Admits `span` as the next layout entry before its bytes are staged.
///
/// The entry limit refuses the first excess span here, before any of its
/// bytes are copied. Ordering and length refusals are recorded by the
/// admission and reported when it finishes, after the stream ends.
fn admit_entry(admission: &mut LayoutAdmission, span: ChunkSpan) -> Result<(), IngestionError> {
    admission
        .push(LayoutEntry::from(span))
        .map_err(|error| match error {
            LayoutValidationError::Allocation { source } => IngestionError::Allocation {
                target: IngestionAllocation::LayoutSpans,
                requested: 1,
                source,
            },
            refusal => IngestionError::Layout(refusal),
        })
}

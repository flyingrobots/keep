//! This module owns the four workloads the sampled transfer comparison
//! times: the transfer pipeline and a caller-owned copy loop, for
//! read-to-write and copy-to-write, over one published deterministic input.
//!
//! The workloads repeat `benches/transfer_pipeline.rs` exactly, including its
//! input generator, so the sampled evidence and the divan benchmark time the
//! same work. Every timed iteration checks its output: read-to-write must
//! deliver the published length, and copy-to-write must publish the source's
//! `BlobId`. A wrong result refuses the run instead of becoming a sample.

use std::hint::black_box;
use std::io::{self, Cursor};

use keep::{
    BlobId, LayoutEntryLimit, NeverCancelled, PublishedBlob, ReferenceStore,
    ReferenceStoreCapacity, StagingLimits, TransferBounds, TransferWindow, WriteSink, copy_layout,
    transfer_layout,
};

use crate::{TransferOperation, TransferSampleError};

/// Store capacity for the source and every copy destination.
const CAPACITY: usize = 64 * 1024 * 1024;

/// One published deterministic input and the store that holds it.
pub(super) struct PublishedInput {
    store: ReferenceStore,
    blob: PublishedBlob,
    length: usize,
    expected_length: u64,
}

impl PublishedInput {
    /// Generates and publishes `length` deterministic bytes.
    pub(super) fn publish(length: usize) -> Result<Self, TransferSampleError> {
        let expected_length = u64::try_from(length)
            .map_err(|_overflow| TransferSampleError::InputLength { length })?;
        let bytes = deterministic_bytes(length)?;
        let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
        let staged = store
            .stage(&mut Cursor::new(&bytes), LayoutEntryLimit::MAXIMUM)
            .map_err(|source| TransferSampleError::Ingestion {
                length,
                source: Box::new(source),
            })?;
        let blob = staged
            .commit(&mut store)
            .map_err(|source| TransferSampleError::Publish {
                length,
                source: Box::new(source),
            })?;
        Ok(Self {
            store,
            blob,
            length,
            expected_length,
        })
    }

    /// The input length in bytes.
    pub(super) const fn length(&self) -> usize {
        self.length
    }

    /// Runs one pipeline iteration of `operation` and checks its output.
    pub(super) fn run_pipeline(
        &self,
        operation: TransferOperation,
    ) -> Result<(), TransferSampleError> {
        match operation {
            TransferOperation::ReadToWrite => self.pipeline_read_to_write(),
            TransferOperation::CopyToWrite => self.pipeline_copy_to_write(),
        }
    }

    /// Runs one caller-owned copy-loop iteration of `operation` and checks
    /// its output.
    pub(super) fn run_copy_loop(
        &self,
        operation: TransferOperation,
    ) -> Result<(), TransferSampleError> {
        match operation {
            TransferOperation::ReadToWrite => self.copy_loop_read_to_write(),
            TransferOperation::CopyToWrite => self.copy_loop_copy_to_write(),
        }
    }

    fn pipeline_read_to_write(&self) -> Result<(), TransferSampleError> {
        let mut sink = WriteSink::new(io::sink());
        let receipt = transfer_layout(
            black_box(&self.store),
            self.blob.layout_id(),
            &mut sink,
            TransferBounds::new(TransferWindow::ONE, &NeverCancelled),
        )
        .map_err(|source| TransferSampleError::Transfer {
            length: self.length,
            source: Box::new(source),
        })?;
        self.admit_length(black_box(receipt.bytes()))
    }

    fn copy_loop_read_to_write(&self) -> Result<(), TransferSampleError> {
        let mut buffer = Vec::new();
        let _receipt = self
            .store
            .reconstruct_layout(self.blob.layout_id(), &mut buffer)
            .map_err(|source| TransferSampleError::Reconstruction {
                length: self.length,
                source: Box::new(source),
            })?;
        let copied = io::copy(&mut Cursor::new(&buffer), &mut io::sink()).map_err(|source| {
            TransferSampleError::CopyLoopWrite {
                length: self.length,
                source,
            }
        })?;
        self.admit_length(black_box(copied))
    }

    fn pipeline_copy_to_write(&self) -> Result<(), TransferSampleError> {
        let mut destination = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
        let receipt = copy_layout(
            black_box(&self.store),
            self.blob.layout_id(),
            &mut destination,
            StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
        )
        .map_err(|source| TransferSampleError::Copy {
            length: self.length,
            source: Box::new(source),
        })?;
        self.admit_identity(black_box(receipt.target()))
    }

    fn copy_loop_copy_to_write(&self) -> Result<(), TransferSampleError> {
        let length = self.length;
        let mut destination = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
        let mut buffer = Vec::new();
        let _receipt = self
            .store
            .reconstruct_layout(self.blob.layout_id(), &mut buffer)
            .map_err(|source| TransferSampleError::Reconstruction {
                length,
                source: Box::new(source),
            })?;
        let staged = destination
            .stage(&mut Cursor::new(&buffer), LayoutEntryLimit::MAXIMUM)
            .map_err(|source| TransferSampleError::Ingestion {
                length,
                source: Box::new(source),
            })?;
        let published =
            staged
                .commit(&mut destination)
                .map_err(|source| TransferSampleError::Publish {
                    length,
                    source: Box::new(source),
                })?;
        self.admit_identity(black_box(published.target()))
    }

    const fn admit_length(&self, observed: u64) -> Result<(), TransferSampleError> {
        if observed == self.expected_length {
            Ok(())
        } else {
            Err(TransferSampleError::WrongLength {
                expected: self.expected_length,
                observed,
            })
        }
    }

    fn admit_identity(&self, observed: BlobId) -> Result<(), TransferSampleError> {
        let expected = self.blob.target();
        if observed == expected {
            Ok(())
        } else {
            Err(TransferSampleError::WrongIdentity { expected, observed })
        }
    }
}

/// The xorshift input of `benches/transfer_pipeline.rs`, byte for byte.
fn deterministic_bytes(length: usize) -> Result<Vec<u8>, TransferSampleError> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(length)
        .map_err(|source| TransferSampleError::Allocation {
            target: "deterministic-input",
            source,
        })?;
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for _ in 0..length {
        state ^= state.wrapping_shl(13);
        state ^= state.wrapping_shr(7);
        state ^= state.wrapping_shl(17);
        bytes.push(u8::try_from(state & 0xff).unwrap_or_default());
    }
    Ok(bytes)
}

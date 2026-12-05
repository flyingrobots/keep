//! This module owns deliberately wrong read views: the reference store with
//! one seeded fault. They exist only to show the differential law can fail.
//!
//! Each fault is one an adapter could plausibly have: a range that loses its
//! final byte while its receipt still claims it, a refusal reported under
//! the wrong class, an identity matched loosely by every method or by the
//! membership answer alone, an output flushed although the contract says it
//! is not, and an error the shared vocabulary does not name. Away from its fault a divergent view forwards
//! to the reference store unchanged, so the steps a fault affects can be
//! stated without consulting the view.

use std::convert::Infallible;
use std::io::{self, Write};

use keep::{
    BlobId, ByteRange, ContentReads, LayoutId, RangePlanError, RangeReadError, RangeReadReceipt,
    ReconstructionError, ReconstructionReceipt, ReferenceStore,
};

use super::observation::Refusal;
use super::observed_reads::ObservedReads;

/// The one way a divergent view departs from the reference store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SeededFault<'stored> {
    /// A nonempty range read whose end lies past this offset withholds its
    /// final byte from the output and returns the unchanged receipt.
    DropsFinalByteOfRangesEndingPast(u64),
    /// A range beyond its target is refused as an absent blob or layout.
    RefusesOutOfBoundsAsAbsence,
    /// A blob the store does not hold is answered as whichever of these
    /// stored blobs has the same digest, whatever length the request claims.
    MatchesBlobsByDigestAlone(&'stored [BlobId]),
    /// A range beyond its target is refused with an error outside the
    /// shared vocabulary.
    RefusesOutOfBoundsOutsideTheVocabulary,
    /// Membership alone is answered true for a blob whose digest equals one
    /// of these stored blobs', whatever length it claims; every read still
    /// refuses it.
    AnswersPresentForStoredDigests(&'stored [BlobId]),
    /// A range read that returns a receipt flushes the caller's output.
    FlushesRangeOutput,
}

/// The reference store with one seeded fault.
pub(super) struct DivergentReads<'store> {
    store: &'store ReferenceStore,
    fault: SeededFault<'store>,
}

impl<'store> DivergentReads<'store> {
    /// `store`, departing from it exactly as `fault` says.
    pub(super) const fn new(store: &'store ReferenceStore, fault: SeededFault<'store>) -> Self {
        Self { store, fault }
    }

    /// The blob actually asked of the store for a request naming `target`.
    fn resolved(&self, target: BlobId) -> BlobId {
        match self.fault {
            SeededFault::MatchesBlobsByDigestAlone(stored) if !self.store.contains_blob(target) => {
                stored
                    .iter()
                    .copied()
                    .find(|held| digest_text(*held) == digest_text(target))
                    .unwrap_or(target)
            }
            _ => target,
        }
    }

    /// Runs one range read with the range faults applied.
    #[expect(
        clippy::result_large_err,
        reason = "the read port fixes the reference store's unboxed error type"
    )]
    fn faulty_range(
        &self,
        requested: ByteRange,
        output: &mut dyn Write,
        absence: RangeReadError,
        read: impl FnOnce(&mut dyn Write) -> Result<RangeReadReceipt, RangeReadError>,
    ) -> Result<RangeReadReceipt, RangeReadError> {
        let result = match self.fault {
            SeededFault::DropsFinalByteOfRangesEndingPast(boundary)
                if requested.end().get() > boundary && !requested.is_empty() =>
            {
                read(&mut FinalByteDropper {
                    output,
                    remaining: requested.length().get(),
                })
            }
            _ => read(output),
        };
        if self.fault == SeededFault::FlushesRangeOutput && result.is_ok() {
            // The fault is the call itself; its result is not the point.
            let _flushed = output.flush();
        }
        match (self.fault, result) {
            (
                SeededFault::RefusesOutOfBoundsAsAbsence,
                Err(RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })),
            ) => Err(absence),
            (
                SeededFault::RefusesOutOfBoundsOutsideTheVocabulary,
                Err(RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })),
            ) => Err(RangeReadError::PlanEntriesUnavailable {
                first: 0,
                end: 0,
                available: 0,
            }),
            (_, result) => result,
        }
    }
}

/// Passes a range's bytes through, except the last of the `remaining` it
/// expects: that byte is reported written and never reaches the output.
struct FinalByteDropper<'output> {
    output: &'output mut dyn Write,
    remaining: u64,
}

impl Write for FinalByteDropper<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let offered = u64::try_from(buffer.len()).map_err(io::Error::other)?;
        let (passed, withheld) = match buffer.split_last() {
            Some((_, body)) if offered >= self.remaining => (body, 1),
            _ => (buffer, 0),
        };
        let accepted = if passed.is_empty() {
            0
        } else {
            self.output.write(passed)?
        };
        let counted = if accepted == passed.len() {
            accepted.saturating_add(withheld)
        } else {
            accepted
        };
        self.remaining = self
            .remaining
            .saturating_sub(u64::try_from(counted).map_err(io::Error::other)?);
        Ok(counted)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

impl ContentReads for DivergentReads<'_> {
    type ReconstructionReceipt = ReconstructionReceipt;
    type RangeReceipt = RangeReadReceipt;
    type ContainsError = Infallible;
    type ReconstructionError = ReconstructionError;
    type RangeError = RangeReadError;

    fn contains_blob(&self, target: BlobId) -> Result<bool, Infallible> {
        let held = self.store.contains_blob(self.resolved(target));
        Ok(match self.fault {
            SeededFault::AnswersPresentForStoredDigests(stored) => {
                held || shares_a_digest(stored, target)
            }
            _ => held,
        })
    }

    fn reconstruct(
        &self,
        target: BlobId,
        output: &mut dyn Write,
    ) -> Result<ReconstructionReceipt, ReconstructionError> {
        ContentReads::reconstruct(self.store, self.resolved(target), output)
    }

    fn reconstruct_layout(
        &self,
        layout_id: LayoutId,
        output: &mut dyn Write,
    ) -> Result<ReconstructionReceipt, ReconstructionError> {
        ContentReads::reconstruct_layout(self.store, layout_id, output)
    }

    #[expect(
        clippy::result_large_err,
        reason = "the read port fixes the reference store's unboxed error type"
    )]
    fn read_range(
        &self,
        target: BlobId,
        requested: ByteRange,
        output: &mut dyn Write,
    ) -> Result<RangeReadReceipt, RangeReadError> {
        let absence = RangeReadError::BlobMissing { requested: target };
        self.faulty_range(requested, output, absence, |output| {
            ContentReads::read_range(self.store, self.resolved(target), requested, output)
        })
    }

    #[expect(
        clippy::result_large_err,
        reason = "the read port fixes the reference store's unboxed error type"
    )]
    fn read_layout_range(
        &self,
        layout_id: LayoutId,
        requested: ByteRange,
        output: &mut dyn Write,
    ) -> Result<RangeReadReceipt, RangeReadError> {
        let absence = RangeReadError::LayoutMissing {
            requested: layout_id,
        };
        self.faulty_range(requested, output, absence, |output| {
            ContentReads::read_layout_range(self.store, layout_id, requested, output)
        })
    }
}

/// A divergent view classifies its results exactly as the reference store
/// does: the faults are in what it returns, not in how it is read.
impl ObservedReads for DivergentReads<'_> {
    fn reconstruction_refusal(error: &ReconstructionError) -> Option<Refusal> {
        ReferenceStore::reconstruction_refusal(error)
    }

    fn range_refusal(error: &RangeReadError) -> Option<Refusal> {
        ReferenceStore::range_refusal(error)
    }

    fn reconstruction_evidence(receipt: ReconstructionReceipt) -> ReconstructionReceipt {
        receipt
    }

    fn range_evidence(receipt: RangeReadReceipt) -> RangeReadReceipt {
        receipt
    }
}

/// The digest coordinate of a blob identity's canonical text.
pub(super) fn digest_text(identity: BlobId) -> String {
    let text = identity.to_string();
    text.rsplit_once(':')
        .map_or_else(String::new, |(_, digest)| digest.to_owned())
}

/// Whether `target` has the digest of one of the `stored` blobs.
pub(super) fn shares_a_digest(stored: &[BlobId], target: BlobId) -> bool {
    stored
        .iter()
        .any(|held| digest_text(*held) == digest_text(target))
}

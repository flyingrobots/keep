//! This module owns an adapter written outside the crate: one blob held in
//! memory, served through `ContentReads` with its own receipt and error
//! types, and able to commit exactly one named fault.
//!
//! With `Fault::None` it is an honest adapter the suite has to pass. Every
//! other fault breaks one requirement of one law and nothing else.

use std::error::Error;
use std::fmt;
use std::io::{self, Cursor, Write};

use keep::read_laws::RefusalOracle;
use keep::{
    BlobId, ByteRange, ContentReads, ContentStaging, LayoutEntryLimit, LayoutId, ReferenceStore,
    ReferenceStoreCapacity, StagedContent, StagingLimits,
};

/// The length of the content every toy adapter holds.
pub(super) const CONTENT_LENGTH: usize = 64;
/// The position of the one byte a flipping fault changes.
pub(super) const FLIPPED_POSITION: usize = 3;
/// How many bytes a writing fault emits before it refuses.
pub(super) const LEAKED_BYTES: usize = 2;

/// The one way a toy adapter departs from the port's read laws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    None,
    MembershipFails,
    PresentReportedAbsent,
    AbsentReportedPresent,
    ReconstructionRefuses,
    ReconstructionFlipsOneByte,
    ExactLayoutRefuses,
    ExactLayoutFlipsOneByte,
    ExactLayoutReceiptDiffers,
    RangeRefuses,
    RangeFlipsOneByte,
    RangeDropsLastByte,
    PastEndServed,
    PastEndRefusedAsInjected,
    PastEndWritesBeforeRefusing,
    AbsentServed,
    AbsentRefusedAsInjected,
    AbsentWritesBeforeRefusing,
}

/// The toy adapter's receipt: how much it emitted and through which entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ToyReceipt {
    pub(super) emitted: usize,
    pub(super) exact_layout_stamp: u8,
}

/// The toy adapter's one error type, used for every operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ToyRefusal {
    BlobAbsent,
    LayoutAbsent,
    PastEnd,
    Injected,
    Output(io::ErrorKind),
}

impl fmt::Display for ToyRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "toy adapter refusal {self:?}")
    }
}

impl Error for ToyRefusal {}

/// How the toy adapter names the refusals the laws require. Both operations
/// share one error type, so each recogniser names its exact variant.
pub(super) const TOY_ORACLE: RefusalOracle<ToyAdapter> = RefusalOracle {
    past_end: |refusal| matches!(refusal, ToyRefusal::PastEnd),
    absent: |refusal| matches!(refusal, ToyRefusal::BlobAbsent),
};

pub(super) struct ToyAdapter {
    target: BlobId,
    layout_id: LayoutId,
    content: Vec<u8>,
    fault: Fault,
}

impl ToyAdapter {
    /// A toy adapter holding 64 known bytes and committing `fault`.
    ///
    /// The identities are real: the blob identity is the content's hash and
    /// the layout identity is the one the reference store commits it under.
    pub(super) fn committing(fault: Fault) -> Result<Self, Box<dyn Error>> {
        let content: Vec<u8> = (0..=u8::MAX).take(CONTENT_LENGTH).collect();
        let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(4096));
        let staged = ContentStaging::stage(
            &mut store,
            &mut Cursor::new(&content),
            StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
        )?;
        let receipt = StagedContent::commit(staged)?;
        Ok(Self {
            target: receipt.target(),
            layout_id: receipt.layout_id(),
            content,
            fault,
        })
    }

    pub(super) const fn target(&self) -> BlobId {
        self.target
    }

    pub(super) const fn layout_id(&self) -> LayoutId {
        self.layout_id
    }

    pub(super) fn content(&self) -> &[u8] {
        &self.content
    }

    /// An identity this adapter does not hold.
    pub(super) fn absent_target() -> Result<BlobId, Box<dyn Error>> {
        Ok(BlobId::hash_bytes(b"content no toy adapter holds")?)
    }

    fn emit(bytes: &[u8], output: &mut dyn Write) -> Result<ToyReceipt, ToyRefusal> {
        output
            .write_all(bytes)
            .map_err(|source| ToyRefusal::Output(source.kind()))?;
        Ok(ToyReceipt {
            emitted: bytes.len(),
            exact_layout_stamp: 0,
        })
    }

    fn emit_flipped(bytes: &[u8], position: usize, output: &mut dyn Write) -> ToyServed {
        let mut flipped = bytes.to_vec();
        if let Some(byte) = flipped.get_mut(position) {
            *byte ^= 0x01;
        }
        Self::emit(&flipped, output)
    }

    fn leak_then(refusal: ToyRefusal, output: &mut dyn Write) -> ToyServed {
        Self::emit(&[0xff; LEAKED_BYTES], output)?;
        Err(refusal)
    }

    fn serve_absent(&self, output: &mut dyn Write) -> ToyServed {
        match self.fault {
            Fault::AbsentServed => Self::emit(&[], output),
            Fault::AbsentRefusedAsInjected => Err(ToyRefusal::Injected),
            Fault::AbsentWritesBeforeRefusing => Self::leak_then(ToyRefusal::BlobAbsent, output),
            _ => Err(ToyRefusal::BlobAbsent),
        }
    }

    fn serve_past_end(&self, output: &mut dyn Write) -> ToyServed {
        match self.fault {
            Fault::PastEndServed => Self::emit(&[], output),
            Fault::PastEndRefusedAsInjected => Err(ToyRefusal::Injected),
            Fault::PastEndWritesBeforeRefusing => Self::leak_then(ToyRefusal::PastEnd, output),
            _ => Err(ToyRefusal::PastEnd),
        }
    }

    fn serve_slice(&self, slice: &[u8], output: &mut dyn Write) -> ToyServed {
        match self.fault {
            Fault::RangeRefuses => Err(ToyRefusal::Injected),
            Fault::RangeFlipsOneByte => Self::emit_flipped(slice, 0, output),
            Fault::RangeDropsLastByte => {
                Self::emit(slice.split_last().map_or(slice, |l| l.1), output)
            }
            _ => Self::emit(slice, output),
        }
    }
}

type ToyServed = Result<ToyReceipt, ToyRefusal>;

impl ContentReads for ToyAdapter {
    type ReconstructionReceipt = ToyReceipt;
    type RangeReceipt = ToyReceipt;
    type ContainsError = ToyRefusal;
    type ReconstructionError = ToyRefusal;
    type RangeError = ToyRefusal;

    fn contains_blob(&self, target: BlobId) -> Result<bool, ToyRefusal> {
        match self.fault {
            Fault::MembershipFails => Err(ToyRefusal::Injected),
            Fault::PresentReportedAbsent => Ok(false),
            Fault::AbsentReportedPresent => Ok(true),
            _ => Ok(target == self.target),
        }
    }

    fn reconstruct(&self, target: BlobId, output: &mut dyn Write) -> ToyServed {
        if target != self.target {
            return self.serve_absent(output);
        }
        match self.fault {
            Fault::ReconstructionRefuses => Err(ToyRefusal::Injected),
            Fault::ReconstructionFlipsOneByte => {
                Self::emit_flipped(&self.content, FLIPPED_POSITION, output)
            }
            _ => Self::emit(&self.content, output),
        }
    }

    fn reconstruct_layout(&self, layout_id: LayoutId, output: &mut dyn Write) -> ToyServed {
        if layout_id != self.layout_id {
            return Err(ToyRefusal::LayoutAbsent);
        }
        match self.fault {
            Fault::ExactLayoutRefuses => Err(ToyRefusal::Injected),
            Fault::ExactLayoutFlipsOneByte => {
                Self::emit_flipped(&self.content, FLIPPED_POSITION, output)
            }
            Fault::ExactLayoutReceiptDiffers => {
                Self::emit(&self.content, output).map(|receipt| ToyReceipt {
                    exact_layout_stamp: 1,
                    ..receipt
                })
            }
            _ => Self::emit(&self.content, output),
        }
    }

    fn read_range(
        &self,
        target: BlobId,
        requested: ByteRange,
        output: &mut dyn Write,
    ) -> ToyServed {
        if target != self.target {
            return Err(ToyRefusal::BlobAbsent);
        }
        let start = usize::try_from(requested.offset().get()).map_err(|_| ToyRefusal::PastEnd)?;
        let end = usize::try_from(requested.end().get()).map_err(|_| ToyRefusal::PastEnd)?;
        match self.content.get(start..end) {
            Some(slice) => self.serve_slice(slice, output),
            None => self.serve_past_end(output),
        }
    }

    fn read_layout_range(
        &self,
        layout_id: LayoutId,
        requested: ByteRange,
        output: &mut dyn Write,
    ) -> ToyServed {
        if layout_id != self.layout_id {
            return Err(ToyRefusal::LayoutAbsent);
        }
        self.read_range(self.target, requested, output)
    }
}

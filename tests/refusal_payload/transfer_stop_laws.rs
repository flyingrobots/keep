//! An external view can name why the transfer writer refused its write.
//!
//! Size: small. Oracle: the transfer contract. A sink refusal or a raised
//! signal stops the transfer at that segment, and no later write reaches the
//! sink. The view here is an implementation of the public, unsealed
//! `ContentReads` trait written outside the crate: it writes two slices and
//! records what each write returned, as a view that wants to stop reading
//! early would. Delete when a public `ContentReads` contract suite asserts
//! the writer's payload.

use std::cell::RefCell;
use std::convert::Infallible;
use std::error::Error;
use std::io::{self, ErrorKind, Write};

use keep::{
    BlobId, ByteRange, CancellationFlag, ContentReads, LayoutId, NeverCancelled, TransferBounds,
    TransferError, TransferSegment, TransferSink, TransferStop, TransferWindow, transfer_blob,
};

/// What one write into the transfer writer returned to the view.
type Observed = Option<(ErrorKind, TransferStop)>;

/// A view that writes two slices and ignores the writer's refusals.
#[derive(Default)]
struct TwoWrites {
    observed: RefCell<Vec<Observed>>,
}

impl TwoWrites {
    fn emit(&self, output: &mut dyn Write) {
        for slice in [&b"first"[..], &b"second"[..]] {
            let stop = output.write(slice).err().and_then(|refused| {
                let stop = refused.get_ref()?.downcast_ref::<TransferStop>()?;
                Some((refused.kind(), *stop))
            });
            self.observed.borrow_mut().push(stop);
        }
    }
}

impl ContentReads for TwoWrites {
    type ReconstructionReceipt = ();
    type RangeReceipt = ();
    type ContainsError = Infallible;
    type ReconstructionError = Infallible;
    type RangeError = Infallible;

    fn contains_blob(&self, _target: BlobId) -> Result<bool, Infallible> {
        Ok(true)
    }

    fn reconstruct(&self, _target: BlobId, output: &mut dyn Write) -> Result<(), Infallible> {
        self.emit(output);
        Ok(())
    }

    fn reconstruct_layout(
        &self,
        _layout_id: LayoutId,
        output: &mut dyn Write,
    ) -> Result<(), Infallible> {
        self.emit(output);
        Ok(())
    }

    fn read_range(
        &self,
        _target: BlobId,
        _requested: ByteRange,
        output: &mut dyn Write,
    ) -> Result<(), Infallible> {
        self.emit(output);
        Ok(())
    }

    fn read_layout_range(
        &self,
        _layout_id: LayoutId,
        _requested: ByteRange,
        output: &mut dyn Write,
    ) -> Result<(), Infallible> {
        self.emit(output);
        Ok(())
    }
}

/// A sink that refuses every segment.
struct RefusingSink;

impl TransferSink for RefusingSink {
    type Error = io::Error;

    fn apply(&mut self, _segment: TransferSegment<'_>) -> Result<(), io::Error> {
        Err(io::Error::other("sink refused"))
    }

    fn acknowledge(&mut self) -> Result<(), io::Error> {
        Ok(())
    }

    fn complete(&mut self) -> Result<(), io::Error> {
        Ok(())
    }
}

/// Every write the view made into a transfer whose sink refuses.
fn writes_into_a_refusing_sink() -> Result<Vec<Observed>, Box<dyn Error>> {
    let view = TwoWrites::default();
    let outcome = transfer_blob(
        &view,
        BlobId::hash_bytes(b"")?,
        &mut RefusingSink,
        TransferBounds::new(TransferWindow::ONE, &NeverCancelled),
    );
    assert!(
        matches!(outcome, Err(TransferError::Sink(_))),
        "the caller must still receive the sink's refusal: {outcome:?}"
    );
    Ok(view.observed.into_inner())
}

#[test]
fn the_write_the_sink_refused_stops_with_the_sink_reason() -> Result<(), Box<dyn Error>> {
    let observed = writes_into_a_refusing_sink()?;
    assert_eq!(
        observed.first(),
        Some(&Some((ErrorKind::Other, TransferStop::Sink)))
    );
    Ok(())
}

#[test]
fn a_write_after_the_transfer_stopped_is_already_stopped() -> Result<(), Box<dyn Error>> {
    let observed = writes_into_a_refusing_sink()?;
    assert_eq!(
        observed.get(1),
        Some(&Some((ErrorKind::Other, TransferStop::AlreadyStopped)))
    );
    Ok(())
}

#[test]
fn a_write_after_the_signal_was_raised_stops_as_cancelled() -> Result<(), Box<dyn Error>> {
    let view = TwoWrites::default();
    let signal = CancellationFlag::new();
    signal.cancel();
    let outcome = transfer_blob(
        &view,
        BlobId::hash_bytes(b"")?,
        &mut RefusingSink,
        TransferBounds::new(TransferWindow::ONE, &signal),
    );
    assert!(
        matches!(
            outcome,
            Err(TransferError::Cancelled {
                segments: 0,
                bytes: 0
            })
        ),
        "the caller must still receive the cancellation: {outcome:?}"
    );
    assert_eq!(
        view.observed.into_inner().first(),
        Some(&Some((ErrorKind::Other, TransferStop::Cancelled)))
    );
    Ok(())
}

//! This module owns the body of the streaming CDC detector's allocation law,
//! parameterized by its input so the default target and the large-input
//! lane run one law at different lengths.
#![allow(
    clippy::redundant_pub_crate,
    reason = "the allocation-law test binaries consume this private law body"
)]

use std::error::Error;
use std::io::Read;

use allocation_counter::{AllocationInfo, measure};
use keep::FastCdc;

/// What one detector run emitted: every span, including the final one.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct DetectorRun {
    /// The number of spans the detector emitted.
    pub(super) spans: u64,
    /// How many spans had exactly the length the caller asked to count.
    pub(super) spans_of_counted_length: u64,
}

/// Feeds all of `input` to one detector, `piece` bytes at a time, and
/// requires that the detector allocated nothing.
///
/// The caller owns `piece` and `input` before the measurement starts, so
/// the measurement covers the detector and the read alone. A `piece` as
/// long as the input feeds it in one call, as the default target always
/// has. `counted_length` names a span length to count, so a caller can
/// check that a repeated block cut at every repetition.
///
/// # Errors
///
/// Returns a chunking or read failure, or a run that emitted no span.
pub(super) fn detector_allocates_nothing(
    label: &str,
    input: &mut impl Read,
    piece: &mut [u8],
    counted_length: u32,
) -> Result<DetectorRun, Box<dyn Error>> {
    let mut run = DetectorRun::default();
    let mut outcome: Result<(), Box<dyn Error>> = Ok(());
    let observed = measure(|| {
        outcome = feed_all(input, piece, counted_length, &mut run);
    });
    outcome?;
    if run.spans == 0 {
        return Err(format!("the detector emitted no span for {label}").into());
    }
    assert_eq!(
        observed,
        AllocationInfo::default(),
        "detector allocated while processing {label}"
    );
    Ok(run)
}

fn feed_all(
    input: &mut impl Read,
    piece: &mut [u8],
    counted_length: u32,
    run: &mut DetectorRun,
) -> Result<(), Box<dyn Error>> {
    let mut detector = FastCdc::new();
    let mut count_span = |length: u32| {
        run.spans = run.spans.saturating_add(1);
        if length == counted_length {
            run.spans_of_counted_length = run.spans_of_counted_length.saturating_add(1);
        }
    };
    loop {
        let read = input.read(piece)?;
        if read == 0 {
            break;
        }
        let bytes = piece.get(..read).ok_or("the read escaped its buffer")?;
        detector.feed(bytes, |span| count_span(span.length().get()))?;
    }
    if let Some(span) = detector.finish()? {
        count_span(span.length().get());
    }
    Ok(())
}

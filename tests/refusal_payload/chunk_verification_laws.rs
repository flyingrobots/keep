//! A stream consumer can name the chunk refusal its reader returns.
//!
//! Size: medium. Oracle: the fixture's catalog holds the layout and none of
//! its chunks, so the first read must refuse entry 0, and the layout and
//! chunk identities are computed from the content independently of the
//! store. `TransferSource::stream_layout` returns the same refusal typed as
//! `TransferSourceError`; the law requires both to agree. Delete when a
//! public transfer-source contract suite asserts the reader's payload.

use std::error::Error;
use std::io::ErrorKind;

use keep::{
    ChunkVerificationError, DurableStore, ReaderAttemptLimit, StoreExpectation, TransferSource,
    TransferSourceError,
};

use super::durable_fixture::{build_missing_chunk, identify, policy};

#[test]
fn a_stream_consumer_reads_the_missing_chunk_refusal_the_source_also_returns()
-> Result<(), Box<dyn Error>> {
    let bytes = b"layout evidence exists but its chunk does not";
    let sandbox = build_missing_chunk("refusal-payload-chunk", bytes)?;
    let identified = identify(bytes)?;
    let layout_id = identified.record.id();
    let chunk = identified
        .spans
        .first()
        .ok_or("nonempty input has no chunk")?
        .id();
    let snapshot = DurableStore::open(
        sandbox.path(),
        policy()?,
        ReaderAttemptLimit::DEFAULT,
        StoreExpectation::NoExpectation,
    )?
    .snapshot()?;

    let mut read = None;
    let streamed = snapshot.stream_layout(layout_id, &mut |_target, reader| {
        read = Some(reader.read_to_end(&mut Vec::new()));
    });

    let refused = read
        .ok_or("the consumer was never called")?
        .err()
        .ok_or("a layout with no chunks was read to its end")?;
    assert_eq!(refused.kind(), ErrorKind::InvalidData);
    assert!(
        matches!(
            refused
                .get_ref()
                .and_then(|payload| payload.downcast_ref::<ChunkVerificationError>()),
            Some(ChunkVerificationError::Missing { layout, index: 0, requested })
                if *layout == layout_id && *requested == chunk
        ),
        "expected the missing-chunk payload with exact coordinates, observed {refused:?}"
    );
    assert!(
        matches!(
            &streamed,
            Err(TransferSourceError::ChunkMissing { layout, index: 0, requested })
                if *layout == layout_id && *requested == chunk
        ),
        "the source's typed return must agree with the reader's payload: {streamed:?}"
    );
    Ok(())
}

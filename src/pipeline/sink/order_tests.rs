//! This module owns the ordering law of `WriteSink`: it applies segments
//! exactly once, in index and offset order. The law needs no store; it
//! builds segments with the pipeline's own constructor, so it stays inside
//! the pipeline. The laws that need a store live beside the reference store.

use super::{TransferSegment, TransferSink, WriteSink, WriteSinkError};

#[test]
fn a_write_sink_applies_segments_exactly_once_in_order() {
    let mut sink = WriteSink::new(Vec::new());
    let first = TransferSegment::new(0, 0, b"abc");
    assert!(sink.apply(first).is_ok());
    assert!(matches!(
        sink.apply(first),
        Err(WriteSinkError::OutOfOrder {
            expected_index: 1,
            observed_index: 0,
            ..
        })
    ));
    assert!(matches!(
        sink.apply(TransferSegment::new(1, 0, b"d")),
        Err(WriteSinkError::OutOfOrder {
            expected_offset: 3,
            observed_offset: 0,
            ..
        })
    ));
    assert!(sink.apply(TransferSegment::new(1, 3, b"d")).is_ok());
    assert_eq!(sink.into_inner(), b"abcd");
}

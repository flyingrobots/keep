//! Small port-level laws: a broken observation write contract refuses with a
//! typed payload. Oracle: callers recover the exact refusal and both byte
//! counts by downcasting the `io::Error` source, never by reading its message.
//! Delete only when `ObservedSegmentStage` stops returning `io::Error`.

use std::error::Error;
use std::io::{self, Write};

use keep::{
    ObservedSegmentStage, SegmentRecordLimit, SegmentStage, SegmentStageObservationRefusal,
    SegmentWriteError, SegmentWritePhase, StagedSegment,
};

use super::Observer;

/// The canonical segment header is the first write of every stage.
const HEADER_LENGTH: usize = 64;

/// Reports one byte more than it was offered, which no lawful stage can write.
struct OverreportingStage;

impl Write for OverreportingStage {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        bytes
            .len()
            .checked_add(1)
            .ok_or_else(|| io::Error::other("write length has no successor"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl SegmentStage for OverreportingStage {
    fn synchronize(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The outer kind a caller sees, and the typed payload it can downcast.
type HeaderRefusal = (io::ErrorKind, Option<SegmentStageObservationRefusal>);

fn header_refusal<S: SegmentStage>(
    begun: Result<StagedSegment<S>, SegmentWriteError>,
) -> Result<HeaderRefusal, Box<dyn Error>> {
    let Err(SegmentWriteError::Write {
        phase: SegmentWritePhase::Header,
        bytes_written: 0,
        source,
    }) = begun
    else {
        return Err("the header write did not refuse before any byte was counted".into());
    };
    let refusal = source
        .get_ref()
        .and_then(|payload| payload.downcast_ref::<SegmentStageObservationRefusal>())
        .copied();
    Ok((source.kind(), refusal))
}

#[test]
fn an_observer_limit_beyond_the_write_refuses_with_both_counts() -> Result<(), Box<dyn Error>> {
    let stage = ObservedSegmentStage::new(OverreportingStage, Observer::Excessive);

    assert_eq!(
        header_refusal(StagedSegment::begin(stage, SegmentRecordLimit::MAXIMUM))?,
        (
            io::ErrorKind::InvalidInput,
            Some(SegmentStageObservationRefusal::WriteLimitExceedsInput {
                requested: HEADER_LENGTH,
                allowed: 65,
            })
        )
    );
    Ok(())
}

#[test]
fn a_stage_reporting_more_than_it_was_offered_refuses_with_both_counts()
-> Result<(), Box<dyn Error>> {
    let stage = ObservedSegmentStage::new(OverreportingStage, Observer::Prefixes);

    // `Observer::Prefixes` offers at most seven bytes of each write.
    assert_eq!(
        header_refusal(StagedSegment::begin(stage, SegmentRecordLimit::MAXIMUM))?,
        (
            io::ErrorKind::InvalidData,
            Some(SegmentStageObservationRefusal::WriteExceedsLimit {
                allowed: 7,
                written: 8,
            })
        )
    );
    Ok(())
}

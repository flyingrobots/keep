//! This module owns the process-death gate at production protocol boundaries.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

use xtask::{
    DurabilityCrashCase, DurabilityCrashOccurrence, DurabilityCrashPoint, DurabilityCrashPosition,
};

const READY: u8 = b'r';

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum DuringTiming {
    Before,
    After,
}

pub(super) struct CrashControl {
    case: DurabilityCrashCase,
    readiness: UnixStream,
}

impl CrashControl {
    pub(super) const fn new(case: DurabilityCrashCase, readiness: UnixStream) -> Self {
        Self { case, readiness }
    }

    pub(super) fn before(
        &mut self,
        point: DurabilityCrashPoint,
        during: DuringTiming,
    ) -> io::Result<()> {
        let position = self.position(point);
        if position == Some(DurabilityCrashPosition::Before)
            || position == Some(DurabilityCrashPosition::During) && during == DuringTiming::Before
        {
            return self.boundary(point);
        }
        Ok(())
    }

    pub(super) fn after(
        &mut self,
        point: DurabilityCrashPoint,
        during: DuringTiming,
    ) -> io::Result<()> {
        let position = self.position(point);
        if position == Some(DurabilityCrashPosition::After)
            || position == Some(DurabilityCrashPosition::During) && during == DuringTiming::After
        {
            return self.boundary(point);
        }
        Ok(())
    }

    pub(super) fn position(&self, point: DurabilityCrashPoint) -> Option<DurabilityCrashPosition> {
        (self.case.point() == point).then(|| self.case.position())
    }

    pub(super) const fn occurrence(&self) -> Option<DurabilityCrashOccurrence> {
        self.case.occurrence()
    }

    pub(super) fn boundary(&mut self, point: DurabilityCrashPoint) -> io::Result<()> {
        if point.sequence() != xtask::DurabilityCrashSequence::Retention {
            return self.await_process_death();
        }
        let position = self
            .position(point)
            .ok_or_else(|| io::Error::other("wrong publication point"))?;
        let observed = DurabilityCrashCase::new(point, position, self.occurrence())
            .map_err(io::Error::other)?;
        self.readiness.write_all(&[READY])?;
        self.readiness
            .write_all(&super::super::child::marker(observed))?;
        self.wait_for_close()
    }

    pub(super) fn await_process_death(&mut self) -> io::Result<()> {
        self.readiness.write_all(&[READY])?;
        self.wait_for_close()
    }

    fn wait_for_close(&mut self) -> io::Result<()> {
        let mut unexpected = [0_u8; 1];
        self.readiness.read_exact(&mut unexpected)?;
        Err(io::Error::other(
            "crash controller resumed a child selected for process death",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{CrashControl, DuringTiming};
    use std::io::Read;
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use xtask::{
        DurabilityCrashCase, DurabilityCrashPoint as Point, DurabilityCrashPosition as Position,
    };

    #[test]
    fn retention_handshake_names_the_reached_boundary() -> Result<(), Box<dyn std::error::Error>> {
        let case = DurabilityCrashCase::new(Point::ReplaceRetentionHead, Position::During, None)?;
        let (child, mut parent) = UnixStream::pair()?;
        parent.shutdown(Shutdown::Write)?;
        let mut control = CrashControl::new(case, child);
        let reply = control.after(Point::ReplaceRetentionHead, DuringTiming::After);
        assert!(matches!(reply, Err(error) if error.kind()==std::io::ErrorKind::UnexpectedEof));
        drop(control);
        let mut frame = Vec::new();
        parent.read_to_end(&mut frame)?;
        assert_eq!(frame, b"rKEEP-CRASH-048\tduring\n");
        Ok(())
    }
}

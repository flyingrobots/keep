//! This module owns applying one admitted ledger row to its frozen fixture:
//! the byte operation, then the row's checksum posture.
//!
//! Re-sealing uses the independent test oracle in `tests/segment/format_oracle.rs`,
//! never production encoders, so the fixture is not regenerated from the code
//! under test.

use std::error::Error;

use crate::format_oracle::seal_segment;
use crate::mutation_ledger::{ChecksumPosture, MutationRow, Operation};

const SEAL_LENGTH: usize = 128;
const SEAL_RECORD_COUNT_OFFSET: usize = 24;

impl MutationRow {
    /// Returns the complete mutated segment bytes for this row.
    ///
    /// # Errors
    ///
    /// Returns an error when the fixture cannot be decoded or a span or seal
    /// coordinate falls outside it.
    pub(crate) fn mutated_segment(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let canonical = self
            .base_fixture
            .bytes()
            .map_err(|error| format!("{}: {error:?}", self.case))?;
        let mut bytes = canonical.clone();
        self.apply_operation(&mut bytes)?;
        match self.checksum_posture {
            ChecksumPosture::Preserve => Ok(bytes),
            ChecksumPosture::Recompute => reseal(&canonical, &bytes),
        }
    }

    fn apply_operation(&self, bytes: &mut [u8]) -> Result<(), Box<dyn Error>> {
        let end = self
            .offset
            .checked_add(self.parameter.len())
            .ok_or("mutation span end overflow")?;
        let span = bytes
            .get_mut(self.offset..end)
            .ok_or_else(|| format!("{}: mutation span leaves its fixture", self.case))?;
        match self.operation {
            Operation::Replace => span.copy_from_slice(&self.parameter),
            Operation::Xor => span
                .iter_mut()
                .zip(&self.parameter)
                .for_each(|(target, mask)| *target ^= mask),
        }
        Ok(())
    }
}

/// Recomputes the seal over the mutated prefix, keeping the canonical
/// fixture's record count.
fn reseal(canonical: &[u8], mutated: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let seal_offset = mutated
        .len()
        .checked_sub(SEAL_LENGTH)
        .ok_or("fixture is shorter than its seal")?;
    let count_offset = seal_offset
        .checked_add(SEAL_RECORD_COUNT_OFFSET)
        .ok_or("seal record-count offset overflow")?;
    let count_end = count_offset
        .checked_add(4)
        .ok_or("seal record-count end overflow")?;
    let count_bytes: [u8; 4] = canonical
        .get(count_offset..count_end)
        .ok_or("fixture seal lacks its record count")?
        .try_into()?;
    let prefix = mutated
        .get(..seal_offset)
        .ok_or("fixture lacks its pre-seal bytes")?;
    seal_segment(prefix, u32::from_be_bytes(count_bytes))
}

//! This module owns the law that an absent blob is reported absent and
//! refused as absent with nothing written.

use super::membership::require_membership;
use super::{
    Membership, ReadLaw, ReadLawObservation, ReadLawViolation, RefusalOracle, RefusalProbe,
};
use crate::BlobId;
use crate::store::ContentReads;

const LAW: ReadLaw = ReadLaw::AbsenceRefuses;

/// Holds `view` to refusing a blob it does not hold.
///
/// `absent` must be an identity the view cannot serve; the caller chooses
/// it, for example by hashing bytes that were never stored. The law
/// requires, in this order:
///
/// 1. `contains_blob(absent)` answers that the blob is absent;
/// 2. `reconstruct(absent)` returns an error, not a receipt;
/// 3. `oracle.absent` recognises that error as the absence refusal;
/// 4. nothing was written to the output.
///
/// The law calls the adapter, so it blocks and does I/O as the adapter
/// does. It allocates whatever a faulty adapter writes before refusing. It
/// does not intentionally panic.
///
/// # Errors
///
/// Returns a [`ReadLawViolation`] naming [`ReadLaw::AbsenceRefuses`] and
/// the first requirement that did not hold, with the expected and the
/// observed state.
pub fn absence_refuses<C: ContentReads>(
    view: &C,
    oracle: &RefusalOracle<C>,
    absent: BlobId,
) -> Result<(), ReadLawViolation<C>> {
    require_membership(view, LAW, absent, Membership::Absent)?;
    let mut output = Vec::new();
    let observation = match view.reconstruct(absent, &mut output) {
        Ok(receipt) => ReadLawObservation::AbsentBlobServed {
            target: absent,
            receipt,
        },
        Err(source) if !(oracle.absent)(&source) => {
            ReadLawObservation::AbsenceRefusalUnrecognized {
                target: absent,
                source,
            }
        }
        Err(_) if output.is_empty() => return Ok(()),
        Err(_) => ReadLawObservation::RefusalEmittedBytes {
            probe: RefusalProbe::AbsentBlob { target: absent },
            emitted: output.len(),
        },
    };
    Err(ReadLawViolation::new(LAW, observation))
}

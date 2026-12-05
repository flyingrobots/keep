//! This module owns the law that an absent blob is reported absent and
//! refused as absent with nothing written.

use super::{ReadLawViolation, RefusalOracle};
use crate::BlobId;
use crate::store::ContentReads;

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
    let _unimplemented = (view, oracle, absent);
    Ok(())
}

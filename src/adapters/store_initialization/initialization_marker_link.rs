//! This module owns the classification of `FORMAT` beside `FORMAT.next`.
//!
//! The root listing holds both names. This module decides whether they are
//! one canonical marker inode in a committed namespace, refuses a demonstrated
//! disagreement, and reports an observation the filesystem failed as that
//! failure. It opens nothing for writing and follows no links.

use std::io;

use crate::adapters::filesystem_directory::FilesystemDirectory as Dir;

use super::initialization_entries::MarkerStage;
use super::{
    StoreInitializationError as Error, StoreInitializationPhase as Phase,
    StoreInitializationPrefix as Prefix, StoreInitializationRefusal as Refusal,
    initialization_namespace as names,
};
use crate::adapters::CanonicalStoreFormatMarker;
use crate::adapters::filesystem_exact_record::{
    self as exact_record, EntryIdentity, ExactRecordError, ExactRecordRefusal,
};
use crate::adapters::filesystem_namespace_refusal::FilesystemEntryKind;

/// Classifies `FORMAT` beside `FORMAT.next`: one canonical inode, committed namespace.
///
/// A name observed not to be a regular file, or opened and read and found not
/// to be that inode with those bytes, is [`Refusal::MarkerLinkMismatch`]. An
/// observation the filesystem failed proves neither agreement nor
/// disagreement, so it is [`Error::Io`] at `ObservePrefix` with the
/// filesystem's error as its source.
pub(super) fn observe_linked(root: &Dir) -> Result<Prefix, Error> {
    drop(open_linked_stage(root)?);
    names::admit_linked_namespace(root).map_err(observation)?;
    Ok(Prefix::MarkerLinked)
}

/// Opens `FORMAT.next` and requires it and `FORMAT` to be one canonical marker inode.
///
/// The rule of [`observe_linked`], which resume applies again to the stage it
/// reopens because the root can change after the locked classification. The
/// returned stage is bound to the inode this call opened.
pub(super) fn open_linked_stage(root: &Dir) -> Result<MarkerStage, Error> {
    // Every open of either name is preceded by its own kind observation,
    // this first open of the stage included.
    require_regular_marker(root, names::MARKER_STAGE)?;
    let stage = exact_record::open_regular(root, names::MARKER_STAGE).map_err(observation)?;
    let identity = EntryIdentity::of_file(&stage).map_err(observation)?;
    verify_link(root, identity)?;
    Ok(MarkerStage::admitted(stage, identity))
}

/// Requires `FORMAT.next` and `FORMAT` to name the canonical marker inode `identity`.
///
/// The rule of [`observe_linked`]: a demonstrated disagreement is
/// [`Refusal::MarkerLinkMismatch`]; a check the filesystem failed is
/// [`Error::Io`] at `ObservePrefix` with its source.
fn verify_link(root: &Dir, identity: EntryIdentity) -> Result<(), Error> {
    let canonical = CanonicalStoreFormatMarker::version_two();
    for name in [names::MARKER_STAGE, names::MARKER] {
        require_regular_marker(root, name)?;
        exact_record::verify_named(root, name, canonical.encoded(), identity)
            .map_err(link_verification)?;
    }
    Ok(())
}

/// Refuses a marker name observed, without following it, not to be a regular file.
///
/// The open that follows is a second observation. If the entry changed in
/// between, that open fails with the filesystem's own error, which stays an
/// I/O failure: nothing is retried.
fn require_regular_marker(root: &Dir, name: &str) -> Result<(), Error> {
    let entry = root.symlink_metadata(name).map_err(observation)?;
    if FilesystemEntryKind::observed(entry.file_type()) == FilesystemEntryKind::File {
        Ok(())
    } else {
        Err(Error::refused(Refusal::MarkerLinkMismatch))
    }
}

/// Separates a demonstrated link mismatch from a verification that did not complete.
///
/// The refusals are listed so that a new one must be classified here.
fn link_verification(error: ExactRecordError) -> Error {
    match error {
        ExactRecordError::Io(source) => observation(source),
        ExactRecordError::Refused(
            ExactRecordRefusal::LengthOverflow
            | ExactRecordRefusal::KindOrLength
            | ExactRecordRefusal::KindLengthOrIdentity
            | ExactRecordRefusal::Bytes
            | ExactRecordRefusal::TrailingBytes
            | ExactRecordRefusal::RemainedVisible,
        ) => Error::refused(Refusal::MarkerLinkMismatch),
    }
}

const fn observation(source: io::Error) -> Error {
    Error::io(Phase::ObservePrefix, source)
}

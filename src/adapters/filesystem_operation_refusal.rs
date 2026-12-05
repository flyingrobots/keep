//! This module owns semantic refusals of local filesystem operations:
//! pinned-entry identity, directory kind, recovery-inventory and namespace
//! bounds, recovery-stage length, and protocol names.
//!
//! Each refusal travels as the payload of the `io::Error` its storage port
//! returns, so callers recover it with `io::Error::get_ref` and
//! `downcast_ref` instead of parsing a message. The `io::ErrorKind` chosen by
//! the constructing adapter is unchanged from the textual error it replaced.

use std::error::Error;
use std::fmt;
use std::num::TryFromIntError;

use super::{FilesystemEntryIdentity, FilesystemEntryKind};

#[cfg(test)]
#[path = "filesystem_operation_refusal_tests.rs"]
mod tests;

/// Why a local filesystem operation refused, distinct from its OS errors.
///
/// Evidence fields carry bounded coordinates and flags, never content bytes
/// or physical paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FilesystemOperationRefusal {
    /// A pinned entry's name no longer refers to a directory.
    DirectoryRequired {
        /// Kind observed without following a symbolic link.
        observed: FilesystemEntryKind,
    },
    /// A pinned entry's name no longer identifies the pinned handle.
    IdentityChanged {
        /// Identity recorded when the entry was pinned.
        expected: FilesystemEntryIdentity,
        /// Identity the name currently resolves to.
        observed: FilesystemEntryIdentity,
    },
    /// A requested recovery-inventory count exceeds the protocol ceiling.
    InventoryLimit {
        /// The protocol ceiling.
        maximum: u64,
        /// The requested count.
        observed: u64,
    },
    /// Recovery-inventory count arithmetic would overflow.
    InventoryCountOverflow {
        /// The count that could not be incremented.
        observed: u64,
    },
    /// A recovery-inventory count does not fit this host's address space.
    InventoryAddressSpace {
        /// The requested count.
        observed: u64,
        /// The original checked conversion failure.
        source: TryFromIntError,
    },
    /// Recovery name capacity cannot include the drift witness.
    InventoryCapacityOverflow {
        /// The requested name count.
        observed: usize,
    },
    /// This platform cannot supply raw Unix recovery entry names.
    RawNamesUnsupported,
    /// An internal protocol directory name has no first component.
    EmptyProtocolName,
    /// A name opened for directory synchronization is not a directory.
    SyncTargetNotDirectory {
        /// Kind observed on the handle opened without following a symbolic link.
        observed: FilesystemEntryKind,
    },
    /// A protocol entry name is not exactly one normal path component.
    EntryNameNotOneComponent,
    /// Counting the entries of a store namespace would overflow.
    NamespaceEntryCountOverflow {
        /// The count that could not be incremented.
        observed: usize,
    },
    /// A recovery stage ended before its expected length was read.
    RecoveryStageTruncated {
        /// Length the stage was admitted with.
        expected: u64,
        /// Bytes read before the stage ended.
        observed: u64,
    },
}

impl fmt::Display for FilesystemOperationRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DirectoryRequired { .. } => "pinned entry is no longer a directory",
            Self::IdentityChanged { .. } => "pinned entry changed identity",
            Self::InventoryLimit { .. } => "recovery count exceeds the protocol maximum",
            Self::InventoryCountOverflow { .. } => "recovery entry count overflowed",
            Self::InventoryAddressSpace { .. } => "recovery count does not fit the address space",
            Self::InventoryCapacityOverflow { .. } => "recovery name capacity overflowed",
            Self::RawNamesUnsupported => "raw recovery entry names require a Unix platform",
            Self::EmptyProtocolName => "protocol directory name is empty",
            Self::SyncTargetNotDirectory { .. } => "sync-capable target is not a directory",
            Self::EntryNameNotOneComponent => "protocol entry must be one normal component",
            Self::NamespaceEntryCountOverflow { .. } => "namespace entry count overflow",
            Self::RecoveryStageTruncated { .. } => {
                "recovery stage ended before the expected boundary"
            }
        })
    }
}

impl Error for FilesystemOperationRefusal {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InventoryAddressSpace { source, .. } => Some(source),
            _ => None,
        }
    }
}

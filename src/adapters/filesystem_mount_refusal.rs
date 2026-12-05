//! This module owns observed device and mount contradictions during admission.
//!
//! The refusal travels as the payload of the `Unsupported` `io::Error` that
//! platform admission returns, so callers recover it with
//! `io::Error::get_ref` and `downcast_ref` instead of parsing a message.

use std::{error::Error, fmt};

/// Why a protocol directory does not share the store root's filesystem.
///
/// A store root receives writer authority only when every protocol directory
/// that exists is on the root's device and mount. Admission compares the
/// device first, so a `Mount` refusal proves the devices agreed.
/// macOS reports the device number for both coordinates, so only `Device` is
/// reported there.
///
/// Both numbers are diagnostic evidence for one observation, not a stable
/// store identity: device and mount identifiers are physical, host-local, and
/// may be reassigned when a volume is detached and attached again.
///
/// This is evidence, not a capability: Keep never accepts one from a caller
/// as proof of anything, and a value's existence proves nothing about a store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FilesystemMountRefusal {
    /// The protocol directory is on another device than the store root.
    Device {
        /// The store root's device number.
        expected: u64,
        /// The protocol directory's device number.
        observed: u64,
    },
    /// The protocol directory is on another mount of the root's device.
    Mount {
        /// The store root's mount identifier.
        expected: u64,
        /// The protocol directory's mount identifier.
        observed: u64,
    },
}

impl fmt::Display for FilesystemMountRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device { expected, observed } => write!(
                formatter,
                "protocol directory device is {observed}, expected {expected}"
            ),
            Self::Mount { expected, observed } => write!(
                formatter,
                "protocol directory mount is {observed}, expected {expected}"
            ),
        }
    }
}

impl Error for FilesystemMountRefusal {}

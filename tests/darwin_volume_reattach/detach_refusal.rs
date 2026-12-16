//! This module owns what a refused detach was: its class, one refused eject, and
//! the error a detach returns.
//!
//! `volume_detach` owns the protocol that produces these.

use std::fmt;

use super::{
    attachment_listing::{Attachment, ListingError},
    hdiutil_invocation::HdiutilFailure,
};

/// One refused eject: the volume was unmounted and the image stayed attached.
#[derive(Debug)]
pub(super) struct EjectRefusal {
    /// Which refusal this is, from one.
    pub(super) attempt: u32,
    /// What `hdiutil` reported.
    pub(super) failure: HdiutilFailure,
    /// What `lsof` reported about the image's device nodes.
    pub(super) holders: String,
}

impl fmt::Display for EjectRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "eject refused (attempt {}): {}\ndevice holders: {}",
            self.attempt, self.failure, self.holders
        )
    }
}

/// Why a mounted image was not detached.
#[derive(Debug)]
pub(super) enum DetachError {
    /// The volume is still mounted: something holds a file or directory on it.
    VolumeHeld {
        /// What `hdiutil` reported.
        failure: HdiutilFailure,
        /// What `lsof` reported about the mount point.
        holders: String,
    },
    /// The volume unmounted, and every eject within the wait bound was refused.
    DeviceHeld {
        /// Each refusal, in order.
        refusals: Vec<EjectRefusal>,
    },
    /// `hdiutil` refused and the image's state explains neither refusal above.
    Unclassified {
        /// What `hdiutil` reported.
        failure: HdiutilFailure,
        /// The `hdiutil info` report read after the refusal.
        listing: String,
    },
    /// The image's state could not be read after a refusal.
    Listing(ListingError),
}

impl fmt::Display for DetachError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VolumeHeld { failure, holders } => write!(
                formatter,
                "the volume is still mounted: {failure}\nvolume holders: {holders}"
            ),
            Self::DeviceHeld { refusals } => {
                write!(formatter, "the image device stayed held:")?;
                refusals
                    .iter()
                    .try_for_each(|refusal| write!(formatter, "\n{refusal}"))
            }
            Self::Unclassified { failure, listing } => write!(
                formatter,
                "{failure}\nthe image is neither mounted nor attached in:\n{listing}"
            ),
            Self::Listing(source) => write!(formatter, "after a refused detach: {source}"),
        }
    }
}

impl std::error::Error for DetachError {}

/// What a refused detach was, judged from `hdiutil`'s exit status and the image's
/// state afterwards.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum RefusalClass {
    /// Busy, and the volume is still mounted.
    VolumeHeld,
    /// Busy, and the volume is unmounted with the image's devices still attached.
    EjectRefused,
    /// Anything else, including a failure that is not the busy status.
    Unexplained,
}

/// Classifies a refused detach. Only a busy exit status is ever waited on: a
/// failure `hdiutil` did not call busy fails closed as unexplained, whatever the
/// image's state.
pub(super) fn classify(failure: &HdiutilFailure, attachment: Option<&Attachment>) -> RefusalClass {
    match attachment {
        Some(attachment) if failure.is_busy() && !attachment.mounts.is_empty() => {
            RefusalClass::VolumeHeld
        }
        Some(attachment) if failure.is_busy() && !attachment.devices.is_empty() => {
            RefusalClass::EjectRefused
        }
        _ => RefusalClass::Unexplained,
    }
}

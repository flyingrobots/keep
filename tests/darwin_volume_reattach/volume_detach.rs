//! This module owns detaching a mounted disk image and classifying a refused detach.
//!
//! `hdiutil detach` unmounts the volume and then ejects the image's device, and
//! reports either step busy. The two refusals have different holders:
//!
//! - **Unmount refused**: a process has a file, directory or working directory open
//!   on the volume. The volume stays mounted. A handle this test process leaked
//!   lands here, so this refusal is never waited on: it fails at once, naming the
//!   holders `lsof` can see.
//! - **Eject refused**: the volume unmounted, so no process holds anything on it, and
//!   something holds the image's device node. The laws never open a device node, so
//!   the holder is outside them. Only this refusal is retried, by device node, up to
//!   an [`EjectAttemptLimit`], until the image is no longer attached.
//!
//! There is no sleep: each refused eject already takes the time `hdiutil` spends
//! asking, and the limit bounds the count.

use std::{
    fmt,
    num::NonZeroU32,
    path::{Path, PathBuf},
    process::Command,
};

use super::{
    attachment_listing::{self, ListingError},
    hdiutil_invocation::{self, HdiutilFailure},
};

/// A mounted disk image, named by where it is mounted and the file that backs it.
#[derive(Clone, Copy)]
pub(super) struct MountedImage<'paths> {
    /// The mount point.
    pub(super) mount: &'paths Path,
    /// The image file.
    pub(super) image: &'paths Path,
}

/// How many refused ejects a detach tolerates before it fails.
#[derive(Clone, Copy)]
pub(super) struct EjectAttemptLimit(NonZeroU32);

impl EjectAttemptLimit {
    /// The bound the reattachment law runs with. A refused eject took about 0.3
    /// seconds where it was measured, so this is a few seconds of asking. It is not
    /// calibrated against a hosted runner: the duration of the hosted holder is
    /// unknown.
    pub(super) const LAW: Self = match NonZeroU32::new(20) {
        Some(attempts) => Self(attempts),
        None => Self(NonZeroU32::MIN),
    };

    /// A limit of `attempts`, which is at least one.
    pub(super) const fn new(attempts: NonZeroU32) -> Self {
        Self(attempts)
    }
}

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
    /// The volume unmounted, and every eject up to the limit was refused.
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

/// Detaches `volume`, calling `observer` with each refused eject before asking again.
///
/// # Errors
///
/// Returns [`DetachError::VolumeHeld`] without retrying when the volume stays
/// mounted, and [`DetachError::DeviceHeld`] when `limit` ejects were refused.
pub(super) fn detach(
    volume: MountedImage<'_>,
    limit: EjectAttemptLimit,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    let Err(failure) = hdiutil_invocation::run(&["detach".as_ref(), volume.mount.as_os_str()])
    else {
        return Ok(());
    };
    let listing = attachment_listing::report().map_err(DetachError::Listing)?;
    let attachment =
        attachment_listing::find(&listing, volume.image).map_err(DetachError::Listing)?;
    let Some(attachment) = attachment else {
        return Err(DetachError::Unclassified { failure, listing });
    };
    if !attachment.mounts.is_empty() {
        let holders = holders(&attachment.mounts);
        return Err(DetachError::VolumeHeld { failure, holders });
    }
    let Some(device) = attachment.devices.first() else {
        return Err(DetachError::Unclassified { failure, listing });
    };
    let unmounted = UnmountedImage {
        image: volume.image,
        device,
        devices: &attachment.devices,
    };
    eject(unmounted, failure, limit, observer)
}

/// An image whose volume is unmounted and whose devices are still attached.
#[derive(Clone, Copy)]
struct UnmountedImage<'paths> {
    image: &'paths Path,
    /// The whole-image device, which an eject names.
    device: &'paths Path,
    devices: &'paths [PathBuf],
}

/// Asks again for the eject of an unmounted image until it is no longer attached.
fn eject(
    unmounted: UnmountedImage<'_>,
    first: HdiutilFailure,
    limit: EjectAttemptLimit,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    let mut refusals = Vec::new();
    let mut failure = first;
    for attempt in 1..=limit.0.get() {
        let refusal = EjectRefusal {
            attempt,
            failure,
            holders: holders(unmounted.devices),
        };
        observer(&refusal);
        refusals.push(refusal);
        if attempt == limit.0.get() {
            break;
        }
        match hdiutil_invocation::run(&["detach".as_ref(), unmounted.device.as_os_str()]) {
            Ok(()) => return Ok(()),
            Err(next) => failure = next,
        }
        // The eject may have completed between the refusal and this question.
        if attachment_listing::attached(unmounted.image)
            .map_err(DetachError::Listing)?
            .is_none()
        {
            return Ok(());
        }
    }
    Err(DetachError::DeviceHeld { refusals })
}

/// What `lsof` reports as open on `names`: a diagnostic, never a decision input.
///
/// Without privilege `lsof` lists only this user's processes, so an empty report
/// does not show that nothing holds the names.
fn holders(names: &[PathBuf]) -> String {
    match Command::new("/usr/sbin/lsof").args(names).output() {
        Ok(listed) if listed.stdout.is_empty() => {
            "none visible to this user (lsof lists other users' processes only for root)".into()
        }
        Ok(listed) => String::from_utf8_lossy(&listed.stdout).into_owned(),
        Err(source) => format!("lsof did not start: {source}"),
    }
}

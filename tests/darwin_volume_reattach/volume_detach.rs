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
    ffi::OsStr,
    num::NonZeroU32,
    path::{Path, PathBuf},
    process::Command,
};

use super::{
    attachment_listing::{self, Attachment},
    detach_refusal::{DetachError, EjectRefusal, RefusalClass, classify},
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

/// Detaches `volume`, calling `observer` with each refused eject before asking again.
///
/// # Errors
///
/// Returns [`DetachError::VolumeHeld`] without retrying when the volume stays
/// mounted, [`DetachError::DeviceHeld`] when `limit` ejects were refused, and
/// [`DetachError::Unclassified`] for a failure that is not a busy refusal.
pub(super) fn detach(
    volume: MountedImage<'_>,
    limit: EjectAttemptLimit,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    detach_by(volume.mount.as_os_str(), volume, limit, observer)
}

/// Detaches the image of `volume` in whatever state it is: mounted, unmounted with
/// its devices attached, or already gone. A law's cleanup uses this.
///
/// # Errors
///
/// As [`detach`].
pub(super) fn release(
    volume: MountedImage<'_>,
    limit: EjectAttemptLimit,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    let attachment = attachment_listing::attached(volume.image).map_err(DetachError::Listing)?;
    let Some(attachment) = attachment else {
        return Ok(());
    };
    // An attachment with neither a mount nor a device is asked for by mount point,
    // which hdiutil refuses, so that state fails as unclassified with its listing.
    let target = if attachment.mounts.is_empty() {
        attachment
            .devices
            .first()
            .map_or(volume.mount, PathBuf::as_path)
    } else {
        volume.mount
    };
    detach_by(target.as_os_str(), volume, limit, observer)
}

/// Asks `hdiutil` to detach `target`, a mount point or device of `volume`'s image.
fn detach_by(
    target: &OsStr,
    volume: MountedImage<'_>,
    limit: EjectAttemptLimit,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    let Err(failure) = hdiutil_invocation::run(&["detach".as_ref(), target]) else {
        return Ok(());
    };
    let listing = attachment_listing::report().map_err(DetachError::Listing)?;
    let attachment =
        attachment_listing::find(&listing, volume.image).map_err(DetachError::Listing)?;
    let unmounted = attachment
        .as_ref()
        .and_then(|attachment| UnmountedImage::of(volume.image, attachment));
    match (
        classify(&failure, attachment.as_ref()),
        &attachment,
        unmounted,
    ) {
        (RefusalClass::VolumeHeld, Some(attachment), _) => {
            let holders = holders(&attachment.mounts);
            Err(DetachError::VolumeHeld { failure, holders })
        }
        (RefusalClass::EjectRefused, _, Some(unmounted)) => {
            eject(unmounted, failure, limit, observer)
        }
        _ => Err(DetachError::Unclassified { failure, listing }),
    }
}

/// An image whose volume is unmounted and whose devices are still attached.
#[derive(Clone, Copy)]
struct UnmountedImage<'paths> {
    image: &'paths Path,
    /// The whole-image device, which an eject names.
    device: &'paths Path,
    devices: &'paths [PathBuf],
}

impl<'paths> UnmountedImage<'paths> {
    fn of(image: &'paths Path, attachment: &'paths Attachment) -> Option<Self> {
        Some(Self {
            image,
            device: attachment.devices.first()?,
            devices: &attachment.devices,
        })
    }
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
        let Err(next) = hdiutil_invocation::run(&["detach".as_ref(), unmounted.device.as_os_str()])
        else {
            return Ok(());
        };
        // The eject may have completed between the refusal and this question.
        let listing = attachment_listing::report().map_err(DetachError::Listing)?;
        let attachment =
            attachment_listing::find(&listing, unmounted.image).map_err(DetachError::Listing)?;
        if attachment.is_none() {
            return Ok(());
        }
        if !next.is_busy() {
            return Err(DetachError::Unclassified {
                failure: next,
                listing,
            });
        }
        failure = next;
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

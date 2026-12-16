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
//!   something holds the image's device node. Outside the detach laws, which hold
//!   it on purpose, the holder is outside this process. Only this refusal is waited
//!   on: the eject is asked for again, by device node, until the image is no longer
//!   attached or an [`EjectWaitBound`] has elapsed.
//!
//! There is no sleep: each refused eject already takes the time `hdiutil` spends
//! asking. The bound is elapsed monotonic time, not a count of refusals, because a
//! refusal's duration differs by host: about 0.6 seconds locally and about 65
//! milliseconds on a hosted runner, where 20 refusals were spent in 1.3 seconds and
//! a holder outside the laws outlasted them (#250).

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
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

/// How long a detach keeps asking for a refused eject before it fails, measured on
/// the monotonic clock from the first refusal. Every refusal is reported, and the
/// bound is checked after each, so a zero bound fails at the first refusal.
#[derive(Clone, Copy)]
pub(super) struct EjectWaitBound(Duration);

impl EjectWaitBound {
    /// The bound the laws run with. Hosted holders outside the laws were measured
    /// holding the device for up to about 2.5 seconds after the unmount (#250). This
    /// is more than ten times that, and still fails a device held for good, such as
    /// one this process leaked, within a minute.
    pub(super) const LAW: Self = Self(Duration::from_secs(30));

    /// A bound of `elapsed`.
    pub(super) const fn new(elapsed: Duration) -> Self {
        Self(elapsed)
    }
}

/// Detaches `volume`, calling `observer` with each refused eject before asking again.
///
/// # Errors
///
/// Returns [`DetachError::VolumeHeld`] without retrying when the volume stays
/// mounted, [`DetachError::DeviceHeld`] when ejects were still refused after `bound`, and
/// [`DetachError::Unclassified`] for a failure that is not a busy refusal.
pub(super) fn detach(
    volume: MountedImage<'_>,
    bound: EjectWaitBound,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    detach_by(volume.mount.as_os_str(), volume, bound, observer)
}

/// Detaches the image of `volume` in whatever state it is: mounted, unmounted with
/// its devices attached, or already gone. A law's cleanup uses this.
///
/// # Errors
///
/// As [`detach`].
pub(super) fn release(
    volume: MountedImage<'_>,
    bound: EjectWaitBound,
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
    detach_by(target.as_os_str(), volume, bound, observer)
}

/// Asks `hdiutil` to detach `target`, a mount point or device of `volume`'s image.
fn detach_by(
    target: &OsStr,
    volume: MountedImage<'_>,
    bound: EjectWaitBound,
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
            eject(unmounted, failure, bound, observer)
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

/// Asks again for the eject of an unmounted image until it is no longer attached,
/// or until `bound` has elapsed since the first refusal.
fn eject(
    unmounted: UnmountedImage<'_>,
    first: HdiutilFailure,
    bound: EjectWaitBound,
    observer: &mut dyn FnMut(&EjectRefusal),
) -> Result<(), DetachError> {
    let started = Instant::now();
    let mut refusals = Vec::new();
    let mut failure = first;
    for attempt in 1..=u32::MAX {
        let refusal = EjectRefusal {
            attempt,
            failure,
            holders: holders(unmounted.devices),
        };
        observer(&refusal);
        refusals.push(refusal);
        if started.elapsed() >= bound.0 {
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

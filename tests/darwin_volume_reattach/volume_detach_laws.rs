//! Laws for what the harness does when `hdiutil` refuses to detach an image.
//!
//! Size: large. The image laws attach the runner's occupier image and are inert
//! without it. Oracle: the holder is one this process creates, so the expected
//! refusal, its classification and the process `lsof` names are known in advance.

use std::{
    error::Error,
    fs::{self, File},
    num::NonZeroU32,
    path::Path,
    process,
};

use super::{
    RunnerImage, attachment_listing,
    attachment_listing::Attachment,
    exclusive_attachments,
    hdiutil_invocation::{self, HdiutilFailureCause},
    volume_detach::{self, DetachError, EjectAttemptLimit},
};

type LawResult = Result<(), Box<dyn Error>>;

/// Opens the whole-image device node of an attached occupier.
fn hold_device(occupier: &RunnerImage) -> Result<File, Box<dyn Error>> {
    let attachment = attachment_listing::attached(Path::new(&occupier.image))?;
    let device = attachment.and_then(|attachment| attachment.devices.into_iter().next());
    Ok(File::open(device.ok_or("the occupier has no device")?)?)
}

/// Ejects whatever a law under test left attached, so one failure leaves no image.
fn eject_leftover(occupier: &RunnerImage) -> LawResult {
    let leftover = attachment_listing::attached(Path::new(&occupier.image))?;
    if let Some(device) = leftover.and_then(|attachment| attachment.devices.into_iter().next()) {
        hdiutil_invocation::run(&["detach".as_ref(), device.as_os_str()])?;
    }
    Ok(())
}

#[test]
fn a_refused_hdiutil_invocation_reports_its_arguments_and_stderr() -> LawResult {
    let absent = Path::new(env!("CARGO_TARGET_TMPDIR")).join("keep-no-such-volume");

    let refused = hdiutil_invocation::run(&["detach".as_ref(), absent.as_os_str()]);

    let failure = refused
        .err()
        .ok_or("hdiutil detached a path that does not exist")?;
    assert_eq!(failure.arguments, ["detach".as_ref(), absent.as_os_str()]);
    let HdiutilFailureCause::Refused { stderr, .. } = &failure.cause else {
        return Err(failure.into());
    };
    // Oracle: hdiutil's own diagnostic prefix; the wording after it is the system's.
    assert!(stderr.contains("hdiutil: detach failed"), "{stderr}");
    let report = failure.to_string();
    assert!(report.contains(&absent.display().to_string()), "{report}");
    assert!(report.contains(stderr.trim_end()), "{report}");
    Ok(())
}

#[test]
fn a_held_image_device_delays_the_eject_until_it_is_released() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    occupier.attach()?;
    let mut held = Some(hold_device(&occupier)?);
    let mut refusals = Vec::new();

    let detached =
        volume_detach::detach(occupier.mounted(), EjectAttemptLimit::LAW, &mut |refusal| {
            refusals.push(refusal.to_string());
            held = None;
        });

    drop(held);
    eject_leftover(&occupier)?;
    assert!(detached.is_ok(), "{detached:?}");
    let [refusal] = refusals.as_slice() else {
        return Err(format!("expected one refused eject, observed {refusals:?}").into());
    };
    // Oracle: this process held the device, so lsof must name it.
    assert!(refusal.contains(&process::id().to_string()), "{refusal}");
    Ok(())
}

#[test]
fn a_device_held_past_the_limit_fails_the_detach_with_every_refusal() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    occupier.attach()?;
    let held = hold_device(&occupier)?;
    let mut observed = 0_u32;

    let detached = volume_detach::detach(
        occupier.mounted(),
        EjectAttemptLimit::new(NonZeroU32::MIN.saturating_add(1)),
        &mut |_| observed = observed.saturating_add(1),
    );

    drop(held);
    eject_leftover(&occupier)?;
    let Err(DetachError::DeviceHeld { refusals }) = detached else {
        return Err(format!("expected the device to stay held, observed {detached:?}").into());
    };
    let attempts: Vec<u32> = refusals.iter().map(|refusal| refusal.attempt).collect();
    assert_eq!((attempts.as_slice(), observed), ([1, 2].as_slice(), 2));
    Ok(())
}

#[test]
fn a_handle_still_open_on_the_volume_fails_the_detach_without_waiting() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    occupier.attach()?;
    let leaked = File::create(Path::new(&occupier.mount).join("keep-leaked-handle"))?;
    let mut observed = 0_u32;

    let detached = volume_detach::detach(occupier.mounted(), EjectAttemptLimit::LAW, &mut |_| {
        observed = observed.saturating_add(1);
    });

    drop(leaked);
    let still_mounted = fs::remove_file(Path::new(&occupier.mount).join("keep-leaked-handle"));
    hdiutil_invocation::run(&["detach".as_ref(), occupier.mount.as_os_str()])?;
    let Err(DetachError::VolumeHeld { holders, .. }) = detached else {
        return Err(format!("expected the volume to stay mounted, observed {detached:?}").into());
    };
    // Oracle: this process held the file, so lsof must name it.
    assert!(holders.contains(&process::id().to_string()), "{holders}");
    assert_eq!(observed, 0, "a held volume must not be waited on");
    still_mounted?;
    Ok(())
}

#[test]
fn a_listing_section_yields_its_devices_and_only_its_mounted_volumes() {
    // Oracle: a report captured from `hdiutil info`, with the paths shortened.
    let listing = "framework       : 704\ndriver          : 704\n\
        ================================================\n\
        image-path      : /scratch/keep cs.sparseimage\n\
        image-alias     : /scratch/keep cs.sparseimage\n\
        /dev/disk4\tGUID_partition_scheme\t\n\
        /dev/disk4s1\t7C3457EF-0000-11AA-AA11-00306543ECAC\t\n\
        /dev/disk5\tEF57347C-0000-11AA-AA11-00306543ECAC\t\n\
        /dev/disk5s1\t41504653-0000-11AA-AA11-00306543ECAC\t/scratch/keep cs\n\
        ================================================\n\
        image-path      : /scratch/occupier.sparseimage\n\
        /dev/disk6\tGUID_partition_scheme\t\n";

    let attachments = attachment_listing::parse(listing);

    let devices = |names: &[&str]| names.iter().map(Into::into).collect::<Vec<_>>();
    assert_eq!(
        attachments,
        [
            Attachment {
                image: "/scratch/keep cs.sparseimage".into(),
                devices: devices(&["/dev/disk4", "/dev/disk4s1", "/dev/disk5", "/dev/disk5s1"]),
                mounts: devices(&["/scratch/keep cs"]),
            },
            Attachment {
                image: "/scratch/occupier.sparseimage".into(),
                devices: devices(&["/dev/disk6"]),
                mounts: Vec::new(),
            },
        ]
    );
}

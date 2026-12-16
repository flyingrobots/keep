//! Laws for what the harness does when `hdiutil` refuses to detach an image.
//!
//! Size: large. Three laws attach the runner's occupier image and are inert without
//! it. Oracle: the holder is one this process creates, so the expected refusal, its
//! classification and the process `lsof` names are known in advance. Something else
//! may hold the device as well, so a law requires what its own holder causes and
//! tolerates refusals it did not cause.

use std::{
    error::Error,
    fs::{self, File},
    ops::RangeInclusive,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{self, ExitStatus},
    time::{Duration, Instant},
};

use super::{
    RunnerImage, attachment_listing,
    attachment_listing::Attachment,
    detach_refusal::{self, DetachError, RefusalClass},
    displayed_failure::LawResult,
    exclusive_attachments,
    hdiutil_invocation::{self, HdiutilFailure, HdiutilFailureCause},
    image_session,
    volume_detach::{self, EjectWaitBound},
};

/// Opens the whole-image device node of an attached occupier.
fn hold_device(occupier: &RunnerImage) -> Result<File, Box<dyn Error>> {
    let attachment = attachment_listing::attached(Path::new(&occupier.image))?;
    let device = attachment.and_then(|attachment| attachment.devices.into_iter().next());
    Ok(File::open(device.ok_or("the occupier has no device")?)?)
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
    let mut refusals = Vec::new();

    let detached = image_session::with_attached(&occupier, || {
        let mut held = Some(hold_device(&occupier)?);
        let bound = EjectWaitBound::LAW;
        let detached = volume_detach::detach(occupier.mounted(), bound, &mut |refusal| {
            refusals.push(refusal.to_string());
            drop(held.take());
        });
        drop(held);
        Ok(detached)
    })?;

    assert!(detached.is_ok(), "{detached:?}");
    let own = process::id().to_string();
    let Some((first, later)) = refusals.split_first() else {
        return Err("the held device did not refuse the eject".into());
    };
    // Oracle: this process held the device, so lsof must name it in the first
    // refusal and in none after the release; another holder may cause those.
    assert!(first.contains(&own), "{first}");
    assert!(
        later.iter().all(|refusal| !refusal.contains(&own)),
        "{later:?}"
    );
    Ok(())
}

/// How many refused ejects the outlasting holder lets pass before it releases: more
/// than the 20 a count-bounded wait allowed. A hosted refusal took about 65
/// milliseconds, so hosted runs spent those 20 in about 1.3 seconds, and a holder
/// outside the laws outlasted them (#250). A local refusal took about 0.6 seconds.
const OUTLASTING_REFUSALS: u32 = 25;

#[test]
fn a_device_held_through_many_quick_refusals_is_waited_out() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    let mut observed = 0_u32;

    let detached = image_session::with_attached(&occupier, || {
        let mut held = Some(hold_device(&occupier)?);
        let detached = volume_detach::detach(occupier.mounted(), EjectWaitBound::LAW, &mut |_| {
            observed = observed.saturating_add(1);
            if observed == OUTLASTING_REFUSALS {
                drop(held.take());
            }
        });
        drop(held);
        Ok(detached)
    })?;

    // Oracle: this process held the device for exactly that many refusals, as the
    // hosted holder of #250 held it for that long; the wait must outlast it.
    assert!(detached.is_ok(), "{detached:?}");
    assert!(observed >= OUTLASTING_REFUSALS, "{observed}");
    Ok(())
}

#[test]
fn a_device_held_past_the_wait_bound_fails_the_detach_with_every_refusal() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    let wait = Duration::from_secs(1);
    let mut observed = 0_u32;

    let (detached, waited) = image_session::with_attached(&occupier, || {
        let held = hold_device(&occupier)?;
        let started = Instant::now();
        let detached =
            volume_detach::detach(occupier.mounted(), EjectWaitBound::new(wait), &mut |_| {
                observed = observed.saturating_add(1);
            });
        let waited = started.elapsed();
        drop(held);
        Ok((detached, waited))
    })?;

    let Err(DetachError::DeviceHeld { refusals }) = detached else {
        return Err(format!("expected the device to stay held, observed {detached:?}").into());
    };
    // Oracle: the device stayed held throughout, so the detach fails only once the
    // bound has elapsed, and reports each refusal the observer saw, in order.
    let attempts: Vec<u32> = refusals.iter().map(|refusal| refusal.attempt).collect();
    let expected: Vec<u32> = RangeInclusive::new(1, observed).collect();
    assert_eq!(attempts, expected);
    assert!(observed >= 1, "{observed}");
    assert!(
        waited >= wait,
        "failed after {waited:?} of a {wait:?} bound"
    );
    Ok(())
}

#[test]
fn a_handle_still_open_on_the_volume_fails_the_detach_without_waiting() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    let mut observed = 0_u32;

    let detached = image_session::with_attached(&occupier, || {
        let name = Path::new(&occupier.mount).join("keep-leaked-handle");
        let leaked = File::create(&name)?;
        let detached = volume_detach::detach(occupier.mounted(), EjectWaitBound::LAW, &mut |_| {
            observed = observed.saturating_add(1);
        });
        drop(leaked);
        // The file is removable only if the volume is still mounted.
        fs::remove_file(&name)?;
        Ok(detached)
    })?;

    let Err(DetachError::VolumeHeld { holders, .. }) = detached else {
        return Err(format!("expected the volume to stay mounted, observed {detached:?}").into());
    };
    // Oracle: this process held the file, so lsof must name it.
    assert!(holders.contains(&process::id().to_string()), "{holders}");
    assert_eq!(observed, 0, "a held volume must not be waited on");
    Ok(())
}

/// An `hdiutil detach` failure with `exit`, as the classifier receives it.
fn detach_failure(exit: i32) -> HdiutilFailure {
    HdiutilFailure {
        arguments: vec!["detach".into()],
        // A wait status carries the exit code in its second byte.
        cause: HdiutilFailureCause::Refused {
            status: ExitStatus::from_raw(exit.saturating_mul(256)),
            stderr: String::new(),
        },
    }
}

#[test]
fn only_a_busy_exit_status_is_classified_as_a_refusal_to_wait_on() {
    let unmounted = Attachment {
        image: "/scratch/occupier.sparseimage".into(),
        devices: vec!["/dev/disk6".into()],
        mounts: Vec::new(),
    };
    let mounted = Attachment {
        mounts: vec!["/scratch/occupier".into()],
        ..unmounted.clone()
    };
    // Oracle: 16 is EBUSY, the status observed for both busy refusals; 1 is the
    // status observed for "detach failed - No such file or directory".
    let classes = [
        (16, &unmounted),
        (16, &mounted),
        (1, &unmounted),
        (1, &mounted),
    ]
    .map(|(exit, attachment)| detach_refusal::classify(&detach_failure(exit), Some(attachment)));

    assert_eq!(
        classes,
        [
            RefusalClass::EjectRefused,
            RefusalClass::VolumeHeld,
            RefusalClass::Unexplained,
            RefusalClass::Unexplained,
        ]
    );
    let absent = detach_refusal::classify(&detach_failure(16), None);
    assert_eq!(absent, RefusalClass::Unexplained);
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

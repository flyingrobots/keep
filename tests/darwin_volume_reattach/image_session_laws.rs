//! Laws for the span during which a law has the occupier image attached.
//!
//! Size: large; inert without the runner's occupier image. Oracle: `hdiutil info`
//! read after the span, which lists the image only while it is attached.

use std::path::Path;

use super::{
    RunnerImage, attachment_listing,
    displayed_failure::LawResult,
    exclusive_attachments,
    image_session::{self, ImageSessionError},
    report_eject_refusal,
    volume_detach::{self, EjectAttemptLimit},
};

#[test]
fn a_failing_body_still_leaves_the_image_detached() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();

    let outcome = image_session::with_attached(&occupier, || -> Result<(), _> {
        Err("the body failed".into())
    });

    let leftover = attachment_listing::attached(Path::new(&occupier.image))?;
    let limit = EjectAttemptLimit::LAW;
    volume_detach::release(occupier.mounted(), limit, &mut report_eject_refusal)?;
    assert_eq!(leftover, None, "the failed body left the image attached");
    let Err(ImageSessionError::Body(body)) = outcome else {
        return Err(format!("expected the body's failure, observed {outcome:?}").into());
    };
    assert_eq!(body.to_string(), "the body failed");
    Ok(())
}

#[test]
fn an_image_attached_before_the_span_is_refused_by_name() -> LawResult {
    let Some(occupier) = RunnerImage::occupier() else {
        return Ok(());
    };
    let _attachments = exclusive_attachments();
    image_session::require_detached(&occupier)?;
    occupier.attach()?;
    let mut body_ran = 0_u32;

    let outcome = image_session::with_attached(&occupier, || {
        body_ran = body_ran.saturating_add(1);
        Ok(())
    });

    let limit = EjectAttemptLimit::LAW;
    volume_detach::release(occupier.mounted(), limit, &mut report_eject_refusal)?;
    let Err(ImageSessionError::AlreadyAttached { image, devices }) = outcome else {
        return Err(format!("expected a refused precondition, observed {outcome:?}").into());
    };
    assert_eq!(image, Path::new(&occupier.image));
    assert!(!devices.is_empty(), "the refusal names no device");
    assert_eq!(body_ran, 0, "the body ran over a pre-attached image");
    Ok(())
}

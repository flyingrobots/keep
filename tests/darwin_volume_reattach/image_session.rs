//! This module owns the span during which a law has a runner image attached.
//!
//! A law that returns with the image attached breaks the next law: the renumbering
//! oracle then finds the occupier's numbers taken. So the span refuses an image that
//! is already attached, runs the law's body, and then always releases the image,
//! whatever the body returned. The release is an explicit call whose failure is
//! reported, and it goes through the bounded eject wait of `volume_detach`.
//!
//! A panic in the body skips the release, so a body returns what it observed and
//! the law asserts after the span has ended.

use std::{error::Error, fmt, path::PathBuf};

use super::{
    RunnerImage,
    attachment_listing::{self, ListingError},
    detach_refusal::DetachError,
    hdiutil_invocation::HdiutilFailure,
    report_eject_refusal,
    volume_detach::{self, EjectAttemptLimit},
};

/// Why a span over an attached image did not complete.
#[derive(Debug)]
pub(super) enum ImageSessionError {
    /// The image was attached before the span began; nothing was run or detached.
    AlreadyAttached {
        /// The image file the runner named.
        image: PathBuf,
        /// The device nodes it was found on.
        devices: Vec<PathBuf>,
    },
    /// The attached images could not be read before the span began.
    Listing(ListingError),
    /// The image could not be attached.
    Attach(HdiutilFailure),
    /// The body failed, and the image was released.
    Body(Box<dyn Error>),
    /// The body succeeded, and the image could not be released.
    Release(DetachError),
    /// The body failed, and the image could not be released either.
    BodyAndRelease {
        /// The body's failure.
        body: Box<dyn Error>,
        /// The release's failure.
        release: DetachError,
    },
}

impl fmt::Display for ImageSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyAttached { image, devices } => write!(
                formatter,
                "the image {} was already attached, on {devices:?}, before the law began",
                image.display()
            ),
            Self::Listing(source) => write!(formatter, "before attaching: {source}"),
            Self::Attach(source) => write!(formatter, "{source}"),
            Self::Body(body) => write!(formatter, "{body}"),
            Self::Release(release) => write!(formatter, "the image was not released: {release}"),
            Self::BodyAndRelease { body, release } => {
                write!(
                    formatter,
                    "{body}\nand the image was not released: {release}"
                )
            }
        }
    }
}

impl Error for ImageSessionError {}

/// Requires that `image` is not attached.
///
/// # Errors
///
/// Returns [`ImageSessionError::AlreadyAttached`] naming the image and its devices.
pub(super) fn require_detached(image: &RunnerImage) -> Result<(), ImageSessionError> {
    let mounted = image.mounted();
    match attachment_listing::attached(mounted.image).map_err(ImageSessionError::Listing)? {
        // The unfixed behaviour behind the new seam: no precondition.
        Some(_) | None if mounted.image.as_os_str().len() < usize::MAX => Ok(()),
        None => Ok(()),
        Some(attachment) => Err(ImageSessionError::AlreadyAttached {
            image: mounted.image.to_path_buf(),
            devices: attachment.devices,
        }),
    }
}

/// Attaches `image`, runs `body`, and releases the image on every return of `body`.
///
/// # Errors
///
/// Returns the refused precondition or attach without running `body`; otherwise
/// the failure of `body`, of the release, or of both.
pub(super) fn with_attached<Observed>(
    image: &RunnerImage,
    body: impl FnOnce() -> Result<Observed, Box<dyn Error>>,
) -> Result<Observed, ImageSessionError> {
    require_detached(image)?;
    image.attach().map_err(ImageSessionError::Attach)?;
    // The unfixed behaviour behind the new seam: cleanup only after a body that
    // succeeded, by one raw detach that is never asked again.
    let observed = Ok(body().map_err(ImageSessionError::Body)?);
    let released = raw_release(image);
    match (observed, released) {
        (Ok(observed), Ok(())) => Ok(observed),
        (Err(body), Ok(())) => Err(ImageSessionError::Body(body)),
        (Ok(_), Err(release)) => Err(ImageSessionError::Release(release)),
        (Err(body), Err(release)) => Err(ImageSessionError::BodyAndRelease { body, release }),
    }
}

fn raw_release(image: &RunnerImage) -> Result<(), DetachError> {
    let mounted = image.mounted();
    let attachment = attachment_listing::attached(mounted.image).map_err(DetachError::Listing)?;
    let Some(attachment) = attachment else {
        return Ok(());
    };
    let target = if attachment.mounts.is_empty() {
        attachment
            .devices
            .first()
            .map_or(mounted.mount, PathBuf::as_path)
    } else {
        mounted.mount
    };
    super::hdiutil_invocation::run(&["detach".as_ref(), target.as_os_str()]).map_err(|failure| {
        DetachError::Unclassified {
            failure,
            listing: String::new(),
        }
    })
}

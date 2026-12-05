//! This module owns reading which disk images are attached, from `hdiutil info`.
//!
//! The listing is `hdiutil`'s text report: one section per attached image, opened by
//! an `image-path` line and followed by one line per device node, tab-separated as
//! node, content hint and mount point. An unmounted node has an empty third field.
//! The property-list form would need a parser dependency for a test harness.

use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use super::hdiutil_invocation::{self, HdiutilFailure};

/// One attached image: its device nodes in listing order, and where they are mounted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attachment {
    /// The image file, as `hdiutil` spells it.
    pub(super) image: PathBuf,
    /// Every device node of the image; the first is the whole-image device.
    pub(super) devices: Vec<PathBuf>,
    /// The mount point of each mounted node.
    pub(super) mounts: Vec<PathBuf>,
}

/// Why the attached images could not be read.
#[derive(Debug)]
pub(super) enum ListingError {
    /// `hdiutil info` did not succeed.
    Hdiutil(HdiutilFailure),
    /// The image file could not be examined.
    Image(io::Error),
}

impl std::fmt::Display for ListingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Hdiutil(failure) => write!(formatter, "{failure}"),
            Self::Image(source) => write!(formatter, "the image file was not examined: {source}"),
        }
    }
}

impl std::error::Error for ListingError {}

/// Parses every section of an `hdiutil info` report.
pub(super) fn parse(listing: &str) -> Vec<Attachment> {
    let mut attachments: Vec<Attachment> = Vec::new();
    for line in listing.lines() {
        if let Some(image) = image_path(line) {
            attachments.push(Attachment {
                image: PathBuf::from(image),
                devices: Vec::new(),
                mounts: Vec::new(),
            });
        } else if let Some(attachment) = attachments.last_mut()
            && line.starts_with("/dev/")
        {
            let mut fields = line.split('\t');
            attachment.devices.extend(fields.next().map(PathBuf::from));
            let mount = fields.nth(1).filter(|mount| !mount.is_empty());
            attachment.mounts.extend(mount.map(PathBuf::from));
        }
    }
    attachments
}

fn image_path(line: &str) -> Option<&str> {
    let (key, value) = line.split_once(':')?;
    (key.trim_end() == "image-path").then(|| value.strip_prefix(' ').unwrap_or(value))
}

/// Finds the attachment of `image`, comparing files by device and inode so that a
/// respelled path still matches. `None` means the image is not attached.
///
/// # Errors
///
/// Returns the `hdiutil info` failure, or the failure to examine `image`.
pub(super) fn attached(image: &Path) -> Result<Option<Attachment>, ListingError> {
    find(&report()?, image)
}

/// Reads the `hdiutil info` report.
///
/// # Errors
///
/// Returns the `hdiutil info` failure.
pub(super) fn report() -> Result<String, ListingError> {
    hdiutil_invocation::output(&["info".as_ref()]).map_err(ListingError::Hdiutil)
}

/// Finds the attachment of `image` in a report, as [`attached`] does.
///
/// # Errors
///
/// Returns the failure to examine `image`.
pub(super) fn find(listing: &str, image: &Path) -> Result<Option<Attachment>, ListingError> {
    let wanted = fs::metadata(image).map_err(ListingError::Image)?;
    Ok(parse(listing).into_iter().find(|attachment| {
        fs::metadata(&attachment.image)
            .is_ok_and(|listed| listed.dev() == wanted.dev() && listed.ino() == wanted.ino())
    }))
}

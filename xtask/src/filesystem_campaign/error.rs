//! This module owns typed filesystem-campaign failures.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use super::filesystem_kind::FilesystemKind;
use super::mount_observation::MountObservation;
use crate::bounded_process::ProcessError;
use crate::diagnostic::{escaped_controls, escaped_path};

/// Why this machine cannot provide a requested kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailability {
    /// The host is not Linux.
    NotLinux,
    /// The caller is root, and the tests must run as an ordinary user.
    CallerIsRoot,
    /// The kernel exposes no loop-device control node.
    NoLoopDevices,
    /// A system tool is not installed.
    MissingTool(&'static str),
    /// `sudo -n` is refused, so nothing can be mounted.
    NoPrivilege,
    /// The kernel has no driver for the kind and could not load one.
    MissingDriver,
}

/// A typed failure of one filesystem campaign.
pub(crate) enum FilesystemCampaignError {
    /// Cleanup failed after another failure.
    Additional {
        primary: Box<Self>,
        additional: Box<Self>,
    },
    /// The campaign ran and did not succeed.
    CampaignFailed { code: Option<i32> },
    /// A named filesystem action failed.
    Io {
        action: &'static str,
        source: io::Error,
    },
    /// Something this command made could not be removed.
    LeftBehind { path: PathBuf, source: Box<Self> },
    /// A scratch root is not on the filesystem that was asked for.
    Misplaced {
        variable: &'static str,
        requested: FilesystemKind,
        expected_mount: String,
        observed: Box<MountObservation>,
    },
    /// A bounded child process could not be run to completion.
    Process(ProcessError),
    /// A system tool reported failure.
    ToolFailed {
        program: &'static str,
        code: Option<i32>,
        diagnostic: String,
    },
    /// This machine cannot provide the requested kind.
    Unavailable(Unavailability),
    /// The kind argument names no supported filesystem.
    UnknownKind(String),
    /// The campaign succeeded without using any scratch root.
    UnusedScratchRoots,
    /// The arguments are not in the documented form.
    Usage,
}

impl FilesystemCampaignError {
    pub(super) const fn io(action: &'static str, source: io::Error) -> Self {
        Self::Io { action, source }
    }
}

impl fmt::Display for Unavailability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLinux => formatter.write_str("loop mounts need Linux"),
            Self::CallerIsRoot => {
                formatter.write_str("the caller is root and tests run as an ordinary user")
            }
            Self::NoLoopDevices => formatter.write_str("/dev/loop-control is missing"),
            Self::MissingTool(program) => write!(formatter, "{program} is not installed"),
            Self::NoPrivilege => formatter.write_str("sudo -n is refused"),
            Self::MissingDriver => formatter.write_str("the kernel has no driver for it"),
        }
    }
}

impl fmt::Debug for FilesystemCampaignError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for FilesystemCampaignError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Additional {
                primary,
                additional,
            } => write!(formatter, "{primary}; additionally {additional}"),
            Self::CampaignFailed { code } => {
                formatter.write_str("campaign failed")?;
                exit_code(formatter, *code)
            }
            Self::Io { action, source } => write!(formatter, "cannot {action}: {source}"),
            Self::LeftBehind { path, source } => {
                formatter.write_str("left behind `")?;
                escaped_path(formatter, path)?;
                write!(formatter, "`: {source}")
            }
            Self::Misplaced {
                variable,
                requested,
                expected_mount,
                observed,
            } => write!(
                formatter,
                "{variable} is not on the requested filesystem: expected default {} mounted at \
                 {expected_mount}, observed {observed}",
                requested.identifier()
            ),
            Self::Process(source) => write!(formatter, "{source}"),
            Self::ToolFailed {
                program,
                code,
                diagnostic,
            } => {
                write!(formatter, "{program} failed")?;
                exit_code(formatter, *code)?;
                formatter.write_str(": ")?;
                escaped_controls(formatter, diagnostic)
            }
            Self::Unavailable(reason) => {
                write!(formatter, "requested filesystem is unavailable: {reason}")
            }
            Self::UnknownKind(kind) => {
                formatter.write_str("unknown filesystem kind `")?;
                escaped_controls(formatter, kind)?;
                formatter.write_str("`")
            }
            Self::UnusedScratchRoots => formatter.write_str(
                "campaign succeeded but used neither scratch root, so it did not test the \
                 provisioned filesystem",
            ),
            Self::Usage => formatter.write_str(
                "usage: cargo xtask filesystem-campaign <ext2|ext3|ext4|btrfs> [--required] \
                 [-- COMMAND [ARGUMENT]...]",
            ),
        }
    }
}

fn exit_code(formatter: &mut fmt::Formatter<'_>, code: Option<i32>) -> fmt::Result {
    match code {
        Some(code) => write!(formatter, " with exit code {code}"),
        None => formatter.write_str(" by signal"),
    }
}

impl Error for FilesystemCampaignError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Additional { primary, .. } => Some(primary.as_ref()),
            Self::Io { source, .. } => Some(source),
            Self::LeftBehind { source, .. } => Some(source.as_ref()),
            Self::Process(source) => Some(source),
            Self::CampaignFailed { .. }
            | Self::Misplaced { .. }
            | Self::ToolFailed { .. }
            | Self::Unavailable(_)
            | Self::UnknownKind(_)
            | Self::UnusedScratchRoots
            | Self::Usage => None,
        }
    }
}

impl From<ProcessError> for FilesystemCampaignError {
    fn from(source: ProcessError) -> Self {
        Self::Process(source)
    }
}

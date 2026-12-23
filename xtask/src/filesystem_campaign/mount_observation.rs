//! This module owns what Linux reports about the mount under a directory.
//!
//! The type names the driver a filesystem was mounted with, not its format:
//! ext2 and ext3 images mounted with `-t ext4` report `ext4`. A report
//! therefore states the kind that was made beside what is observed.

use std::fmt;
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const MOUNT_TABLE: &str = "/proc/self/mountinfo";

/// One row of the mount table, with its text exactly as the kernel wrote it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MountObservation {
    id: String,
    pub(super) mount_point: String,
    pub(super) filesystem_type: String,
    source: String,
    mount_options: String,
    filesystem_options: String,
}

impl MountObservation {
    /// Observes the mount that holds `directory`, through an opened descriptor.
    pub(super) fn of_directory(directory: &Path) -> io::Result<Self> {
        let opened = File::open(directory)?;
        let descriptor = format!("/proc/self/fdinfo/{}", opened.as_raw_fd());
        let description = fs::read_to_string(descriptor)?;
        let id = description
            .lines()
            .find_map(|line| line.strip_prefix("mnt_id:"))
            .map(str::trim)
            .ok_or_else(|| io::Error::other("descriptor information has no mount identifier"))?;
        mount_table()?
            .into_iter()
            .find(|mount| mount.id == id)
            .ok_or_else(|| io::Error::other("mount table has no row for the opened directory"))
    }

    /// Whether anything is mounted exactly at `mount_point`.
    pub(super) fn exists_at(mount_point: &Path) -> io::Result<bool> {
        let expected = mount_table_path(mount_point);
        Ok(mount_table()?
            .iter()
            .any(|mount| mount.mount_point == expected))
    }

    /// Parses one `/proc/self/mountinfo` row; `None` when a field is missing.
    pub(super) fn parse(row: &str) -> Option<Self> {
        let (mount, filesystem) = row.split_once(" - ")?;
        let mut mount = mount.split(' ');
        let mut filesystem = filesystem.split(' ');
        Some(Self {
            id: mount.next()?.to_owned(),
            mount_point: mount.nth(3)?.to_owned(),
            mount_options: mount.next()?.to_owned(),
            filesystem_type: filesystem.next()?.to_owned(),
            source: filesystem.next()?.to_owned(),
            filesystem_options: filesystem.next()?.to_owned(),
        })
    }

    /// Whether the mount or its filesystem carries exactly `option`.
    pub(super) fn has_option(&self, option: &str) -> bool {
        [&self.mount_options, &self.filesystem_options]
            .into_iter()
            .flat_map(|options| options.split(','))
            .any(|observed| observed == option)
    }
}

impl fmt::Display for MountObservation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "type={} mount-point={} source={} mount-options={} filesystem-options={}",
            self.filesystem_type,
            self.mount_point,
            self.source,
            self.mount_options,
            self.filesystem_options
        )
    }
}

/// Spells a path as the mount table does: blanks and backslashes in octal.
pub(super) fn mount_table_path(path: &Path) -> String {
    String::from_utf8_lossy(path.as_os_str().as_bytes())
        .replace('\\', "\\134")
        .replace(' ', "\\040")
        .replace('\t', "\\011")
        .replace('\n', "\\012")
}

fn mount_table() -> io::Result<Vec<MountObservation>> {
    let table = fs::read(MOUNT_TABLE)?;
    String::from_utf8_lossy(&table)
        .lines()
        .map(|row| {
            MountObservation::parse(row)
                .ok_or_else(|| io::Error::other("mount table row is not in the documented form"))
        })
        .collect()
}

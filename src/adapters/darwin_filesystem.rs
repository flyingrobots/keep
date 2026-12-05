//! This module owns Darwin directory observations and local APFS admission.

use std::{
    fs::File,
    io,
    path::{Component, Path},
};

use cap_fs_ext::MetadataExt;
use cap_std::fs::Dir;
use rustix::fs::{CWD, Mode, OFlags, fstatfs, openat};

use super::filesystem_directory_coordinate::FilesystemDirectoryCoordinate;
use super::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;
use super::platform_filesystem::PlatformFilesystem;

pub(super) struct DarwinFilesystem;

impl PlatformFilesystem for DarwinFilesystem {
    fn open_root(&self, path: &Path) -> io::Result<Dir> {
        let start = if path.is_absolute() { "/" } else { "." };
        let mut current = openat(CWD, start, directory_flags(), Mode::empty())?;
        for component in path.components() {
            match component {
                Component::RootDir | Component::CurDir => {}
                Component::Normal(name) => {
                    current = openat(&current, name, directory_flags(), Mode::empty())?;
                }
                Component::ParentDir => {
                    current = openat(&current, "..", directory_flags(), Mode::empty())?;
                }
                Component::Prefix(_) => return Err(Refusal::RootPrefix.into_io()),
            }
        }
        Ok(Dir::from_std_file(File::from(current)))
    }

    fn admit_directory(&self, directory: &Dir) -> io::Result<FilesystemDirectoryCoordinate> {
        let observed = fstatfs(directory)?;
        let type_name = observed
            .f_fstypename
            .map(|byte| u8::from_ne_bytes(byte.to_ne_bytes()));
        admit_darwin_properties(type_name, observed.f_flags)?;
        let metadata = directory.dir_metadata()?;
        let device = u32::try_from(metadata.dev())
            .map_err(|source| io::Error::new(io::ErrorKind::Unsupported, source))?;
        // Each mounted APFS volume has its own st_dev, and fsid only repeats it
        // beside the filesystem type, so one observation serves both coordinates.
        let device = u64::from(device);
        Ok(FilesystemDirectoryCoordinate::new(device, device))
    }
}

/// Admits only a writable local APFS mount, from its observed properties.
///
/// Requirements are checked in this order, so a refusal names the first one
/// unmet: filesystem type, then writability, then locality.
fn admit_darwin_properties(type_name: [u8; 16], mount_flags: u32) -> io::Result<()> {
    // Darwin's public mount flags. Native APFS admission excludes snapshots
    // mounted read-only and network filesystems even if a name resembles APFS.
    const READ_ONLY: u32 = 0x0000_0001;
    const LOCAL: u32 = 0x0000_1000;
    if !type_name.starts_with(b"apfs\0") {
        return Err(Refusal::ApfsRequired {
            observed: type_name,
        }
        .into_io());
    }
    if mount_flags & READ_ONLY != 0 {
        return Err(Refusal::ReadOnlyMount.into_io());
    }
    if mount_flags & LOCAL == 0 {
        return Err(Refusal::RemoteMount.into_io());
    }
    Ok(())
}

fn directory_flags() -> OFlags {
    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC
}

#[cfg(test)]
#[path = "darwin_filesystem_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "darwin_profile_admission_tests.rs"]
mod profile_admission_tests;

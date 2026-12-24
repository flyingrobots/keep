//! This module owns Linux descriptor observations and ext4 admission.

use std::{fs::File, io, path::Path};

use cap_std::fs::Dir;
use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};

use super::filesystem_directory_coordinate::FilesystemDirectoryCoordinate;
use super::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;
use super::linux_ext4_format;
use super::linux_ext4_journal::Ext4Directory;
use super::platform_filesystem::PlatformFilesystem;

pub(super) struct LinuxFilesystem;

impl PlatformFilesystem for LinuxFilesystem {
    fn open_root(&self, store_root: &Path) -> io::Result<Dir> {
        let descriptor = openat2(
            CWD,
            store_root,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::NO_MAGICLINKS | ResolveFlags::NO_SYMLINKS,
        )?;
        Ok(Dir::from_std_file(File::from(descriptor)))
    }

    fn admit_directory(&self, directory: &Dir) -> io::Result<FilesystemDirectoryCoordinate> {
        let file = directory.try_clone()?.into_std_file();
        let observed = linux_directory_properties(&file)?;
        admit_linux_properties(
            observed.filesystem_type,
            observed.mount_flags,
            observed.inode_flags,
        )?;
        linux_ext4_format::admit(
            &file,
            Ext4Directory {
                inode_flags: observed.inode_flags,
                device_major: observed.device_major,
                device_minor: observed.device_minor,
            },
        )?;
        Ok(linux_directory_coordinate(
            observed.device_major,
            observed.device_minor,
            observed.mount_id,
        ))
    }
}

#[derive(Clone, Copy)]
struct LinuxDirectoryProperties {
    filesystem_type: rustix::fs::FsWord,
    mount_flags: rustix::fs::StatVfsMountFlags,
    inode_flags: u32,
    device_major: u32,
    device_minor: u32,
    mount_id: u64,
}

fn linux_directory_properties(file: &std::fs::File) -> io::Result<LinuxDirectoryProperties> {
    use rustix::fs::{AtFlags, fstatfs, fstatvfs, ioctl_getflags, statx};

    let filesystem = fstatfs(file)?;
    let mount = fstatvfs(file)?;
    let inode_flags = ioctl_getflags(file)?;
    let status = statx(file, ".", AtFlags::empty(), COORDINATE_FIELDS)?;
    require_coordinate_fields(status.stx_mask)?;
    Ok(LinuxDirectoryProperties {
        filesystem_type: filesystem.f_type,
        mount_flags: mount.f_flag,
        inode_flags: inode_flags.bits(),
        device_major: status.stx_dev_major,
        device_minor: status.stx_dev_minor,
        mount_id: status.stx_mnt_id,
    })
}

/// The `statx` fields a directory coordinate is built from.
const COORDINATE_FIELDS: rustix::fs::StatxFlags =
    rustix::fs::StatxFlags::BASIC_STATS.union(rustix::fs::StatxFlags::MNT_ID);

/// Refuses a `statx` answer that left a coordinate field unfilled.
fn require_coordinate_fields(observed_mask: u32) -> io::Result<()> {
    let observed = rustix::fs::StatxFlags::from_bits_retain(observed_mask);
    if observed.contains(COORDINATE_FIELDS) {
        Ok(())
    } else {
        Err(Refusal::CoordinateUnobserved {
            required: COORDINATE_FIELDS.bits(),
            observed: observed_mask,
        }
        .into_io())
    }
}

fn linux_directory_coordinate(
    device_major: u32,
    device_minor: u32,
    mount_id: u64,
) -> FilesystemDirectoryCoordinate {
    let device = rustix::fs::makedev(device_major, device_minor);
    FilesystemDirectoryCoordinate::new(device, mount_id)
}

fn admit_linux_properties(
    filesystem_type: rustix::fs::FsWord,
    mount_flags: rustix::fs::StatVfsMountFlags,
    inode_flags: u32,
) -> io::Result<()> {
    // These values are the Linux UAPI ext4 superblock magic and per-directory
    // casefold inode flag. Keeping them local makes the admitted profile
    // visible at the exact decision boundary.
    const EXT4_SUPER_MAGIC: rustix::fs::FsWord = 0x0000_ef53;
    const EXT4_CASEFOLD_FLAG: u32 = 0x4000_0000;

    // Requirements are checked in this order, so a refusal names the first
    // one unmet: filesystem type, then writability, then case sensitivity.
    // The ext4 format comes last (`linux_ext4_format`): a journal is in use on a
    // writable mount only.
    if filesystem_type != EXT4_SUPER_MAGIC {
        return Err(Refusal::Ext4Required {
            expected: i128::from(EXT4_SUPER_MAGIC),
            observed: i128::from(filesystem_type),
        }
        .into_io());
    }
    if mount_flags.contains(rustix::fs::StatVfsMountFlags::RDONLY) {
        return Err(Refusal::ReadOnlyMount.into_io());
    }
    if inode_flags & EXT4_CASEFOLD_FLAG != 0 {
        return Err(Refusal::CaseFoldingDirectory { inode_flags }.into_io());
    }
    Ok(())
}

#[cfg(test)]
#[path = "filesystem_platform_profile_tests.rs"]
mod tests;

//! This module owns sync-capable capability directory admission.

use std::io;

use crate::adapters::filesystem_directory::FilesystemDirectory as Dir;
use cap_fs_ext::{
    FollowSymlinks, OpenOptionsFollowExt, OpenOptionsMaybeDirExt, OpenOptionsSyncExt,
};
use cap_std::fs::OpenOptions;

use super::{FilesystemEntryKind, FilesystemOperationRefusal};

pub(super) fn open(parent: &Dir, name: &str) -> io::Result<Dir> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .maybe_dir(true)
        .follow(FollowSymlinks::No)
        .nonblock(true);
    let file = parent.open_with(name, &options)?;
    let kind = file.metadata()?.file_type();
    if !kind.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            FilesystemOperationRefusal::SyncTargetNotDirectory {
                observed: FilesystemEntryKind::observed(kind),
            },
        ));
    }
    Ok(Dir::from_std_file(file.into_std()))
}

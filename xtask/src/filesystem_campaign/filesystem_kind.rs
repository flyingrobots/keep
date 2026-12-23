//! This module owns the closed set of filesystem kinds a campaign may name.

/// One filesystem kind, made by its own `mkfs` program with default settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FilesystemKind {
    /// ext2, which has no journal.
    Ext2,
    /// ext3: the ext2 layout with a journal.
    Ext3,
    /// ext4, the Linux filesystem Keep admits.
    Ext4,
    /// Btrfs with default settings: copy-on-write data with checksums.
    Btrfs,
}

impl FilesystemKind {
    /// Every kind, in the order the usage text names them.
    pub(super) const ALL: [Self; 4] = [Self::Ext2, Self::Ext3, Self::Ext4, Self::Btrfs];

    /// Parses the exact command-line name.
    pub(super) fn from_identifier(identifier: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.identifier() == identifier)
    }

    /// The command-line name, which is also the kernel driver's name.
    pub(super) const fn identifier(self) -> &'static str {
        match self {
            Self::Ext2 => "ext2",
            Self::Ext3 => "ext3",
            Self::Ext4 => "ext4",
            Self::Btrfs => "btrfs",
        }
    }

    /// The program that makes this kind.
    pub(super) const fn make_program(self) -> &'static str {
        match self {
            Self::Ext2 => "mkfs.ext2",
            Self::Ext3 => "mkfs.ext3",
            Self::Ext4 => "mkfs.ext4",
            Self::Btrfs => "mkfs.btrfs",
        }
    }

    /// The arguments that make it without discarding the image's free blocks.
    ///
    /// Each program discards them by default. On an image file that gives the
    /// reserved space back to the host.
    pub(super) const fn keep_reservation(self) -> &'static [&'static str] {
        match self {
            Self::Ext2 | Self::Ext3 | Self::Ext4 => &["-E", "nodiscard"],
            Self::Btrfs => &["--nodiscard"],
        }
    }

    /// Mount options that take a filesystem outside its default settings.
    pub(super) const fn refused_options(self) -> &'static [&'static str] {
        match self {
            Self::Ext2 | Self::Ext3 | Self::Ext4 => &[],
            Self::Btrfs => &["nodatacow", "nodatasum"],
        }
    }

    /// Whether `/proc/filesystems` text lists this kind's driver.
    pub(super) fn is_registered(self, filesystems: &str) -> bool {
        filesystems
            .lines()
            .filter_map(|line| line.split_whitespace().last())
            .any(|driver| driver == self.identifier())
    }
}

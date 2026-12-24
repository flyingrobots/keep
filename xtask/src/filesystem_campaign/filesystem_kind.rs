//! This module owns the closed set of filesystem kinds a campaign may name.

/// One filesystem kind, made by its own `mkfs` program.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FilesystemKind {
    /// ext2, which has no journal.
    Ext2,
    /// ext2 mounted by the ext4 driver.
    Ext2AsExt4,
    /// ext2 with the `extents` feature, which only the ext4 driver mounts.
    Ext2WithExtents,
    /// ext3: the ext2 layout with a journal.
    Ext3,
    /// ext3 mounted by the ext4 driver.
    Ext3AsExt4,
    /// ext4, the Linux filesystem Keep admits.
    Ext4,
    /// ext4 with the `inline_data` feature, whose small directories have no
    /// extents flag.
    Ext4WithInlineData,
    /// Btrfs with default settings: copy-on-write data with checksums.
    Btrfs,
}

impl FilesystemKind {
    /// Every kind, in the order the usage text names them.
    pub(super) const ALL: [Self; 8] = [
        Self::Ext2,
        Self::Ext2AsExt4,
        Self::Ext2WithExtents,
        Self::Ext3,
        Self::Ext3AsExt4,
        Self::Ext4,
        Self::Ext4WithInlineData,
        Self::Btrfs,
    ];

    /// Parses the exact command-line name.
    pub(super) fn from_identifier(identifier: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.identifier() == identifier)
    }

    /// The command-line name.
    pub(super) const fn identifier(self) -> &'static str {
        match self {
            Self::Ext2 => "ext2",
            Self::Ext2AsExt4 => "ext2-as-ext4",
            Self::Ext2WithExtents => "ext2-with-extents",
            Self::Ext3 => "ext3",
            Self::Ext3AsExt4 => "ext3-as-ext4",
            Self::Ext4 => "ext4",
            Self::Ext4WithInlineData => "ext4-with-inline-data",
            Self::Btrfs => "btrfs",
        }
    }

    /// The filesystem type it is mounted as, which the mount table reports.
    pub(super) const fn driver(self) -> &'static str {
        match self {
            Self::Ext2 => "ext2",
            Self::Ext3 => "ext3",
            Self::Ext2AsExt4
            | Self::Ext2WithExtents
            | Self::Ext3AsExt4
            | Self::Ext4
            | Self::Ext4WithInlineData => "ext4",
            Self::Btrfs => "btrfs",
        }
    }

    /// The program that makes this kind.
    pub(super) const fn make_program(self) -> &'static str {
        match self {
            Self::Ext2 | Self::Ext2AsExt4 | Self::Ext2WithExtents => "mkfs.ext2",
            Self::Ext3 | Self::Ext3AsExt4 => "mkfs.ext3",
            Self::Ext4 | Self::Ext4WithInlineData => "mkfs.ext4",
            Self::Btrfs => "mkfs.btrfs",
        }
    }

    /// The arguments that take it away from its program's default features.
    pub(super) const fn features(self) -> &'static [&'static str] {
        match self {
            Self::Ext2WithExtents => &["-O", "extents"],
            Self::Ext4WithInlineData => &["-O", "inline_data"],
            Self::Ext2
            | Self::Ext2AsExt4
            | Self::Ext3
            | Self::Ext3AsExt4
            | Self::Ext4
            | Self::Btrfs => &[],
        }
    }

    /// The arguments that make it without discarding the image's free blocks.
    ///
    /// Each program discards them by default. On an image file that gives the
    /// reserved space back to the host.
    pub(super) const fn keep_reservation(self) -> &'static [&'static str] {
        match self {
            Self::Btrfs => &["--nodiscard"],
            _ => &["-E", "nodiscard"],
        }
    }

    /// Mount options that take a filesystem outside its default settings.
    pub(super) const fn refused_options(self) -> &'static [&'static str] {
        match self {
            Self::Btrfs => &["nodatacow", "nodatasum"],
            _ => &[],
        }
    }

    /// Whether `/proc/filesystems` text lists this kind's driver.
    pub(super) fn is_registered(self, filesystems: &str) -> bool {
        filesystems
            .lines()
            .filter_map(|line| line.split_whitespace().last())
            .any(|driver| driver == self.driver())
    }
}

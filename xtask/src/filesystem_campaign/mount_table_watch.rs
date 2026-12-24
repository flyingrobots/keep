//! This module owns noticing that the mount table changed during a campaign.
//!
//! An opened mount table reports an exceptional condition once any mount of
//! its namespace came, went or moved since it was opened. That also shows a
//! mount that is gone again. It does not say which mount it was, so a change
//! made by another program on the machine looks the same.

use std::fs::File;
use std::io;

use rustix::event::{PollFd, PollFlags, Timespec, poll};

/// The mount table as it was opened before the campaign.
pub(super) struct MountTableWatch(File);

impl MountTableWatch {
    /// Starts watching the mount table of this process's namespace.
    pub(super) fn start() -> io::Result<Self> {
        File::open("/proc/self/mountinfo").map(Self)
    }

    /// Whether the table changed since the watch started or last answered.
    pub(super) fn has_changed(&self) -> io::Result<bool> {
        let now = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let mut table = [PollFd::new(&self.0, PollFlags::PRI)];
        poll(&mut table, Some(&now))?;
        let [table] = table;
        Ok(table.revents().contains(PollFlags::PRI))
    }
}

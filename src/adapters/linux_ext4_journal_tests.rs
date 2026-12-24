//! Laws of the journal observation in `/sys`.
//!
//! The trees imitate the part of `/sys` that is read, in an ordinary directory.

use std::fs::{self, File};
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Ext4Directory, Journal, admit_through, observe_journal};
use crate::adapters::filesystem_profile_refusal::FilesystemProfileRefusal as Refusal;

const EXTENTS_FLAG: u32 = 0x0008_0000;
const MAJOR: u32 = 7;
const MINOR: u32 = 3;

/// A tree in which device 7:3 is `loop3`, removed when it is dropped.
struct Tree(PathBuf);

impl Tree {
    fn create(name: &str) -> io::Result<Self> {
        let root = std::env::temp_dir().join(format!("keep-sysfs-{name}-{}", std::process::id()));
        fs::create_dir(&root)?;
        let tree = Self(root);
        for directory in ["dev/block", "class/block", "devices/loop3", "fs/ext4/loop3"] {
            fs::create_dir_all(tree.0.join(directory))?;
        }
        symlink("../../devices/loop3", tree.0.join("dev/block/7:3"))?;
        symlink("../../devices/loop3", tree.0.join("class/block/loop3"))?;
        Ok(tree)
    }

    fn with_task(name: &str, task: &str) -> io::Result<Self> {
        let tree = Self::create(name)?;
        fs::write(tree.0.join("fs/ext4/loop3/journal_task"), task)?;
        Ok(tree)
    }

    fn open(&self) -> io::Result<OwnedFd> {
        File::open(&self.0).map(OwnedFd::from)
    }

    fn observe(&self) -> io::Result<Option<Journal>> {
        Ok(observe_journal(self.open()?, MAJOR, MINOR))
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const fn directory(inode_flags: u32) -> Ext4Directory {
    Ext4Directory {
        inode_flags,
        device_major: MAJOR,
        device_minor: MINOR,
    }
}

fn refusal(outcome: io::Result<()>) -> Option<Refusal> {
    outcome.err()?.get_ref()?.downcast_ref::<Refusal>().copied()
}

#[test]
fn a_journal_thread_shows_a_journal_in_use_also_from_another_process_namespace() -> io::Result<()> {
    for (name, task) in [("thread", "412\n"), ("namespace", "0\n")] {
        let tree = Tree::with_task(name, task)?;

        assert_eq!(tree.observe()?, Some(Journal::InUse), "{task:?}");
        let outcome = admit_through(directory(EXTENTS_FLAG), || tree.open());
        assert!(outcome.is_ok(), "{outcome:?}");
    }
    Ok(())
}

#[test]
fn a_filesystem_that_uses_no_journal_is_refused() -> io::Result<()> {
    let tree = Tree::with_task("none", "<none>\n")?;
    let outcome = admit_through(directory(EXTENTS_FLAG), || tree.open());

    assert_eq!(refusal(outcome), Some(Refusal::Ext4JournalNotInUse));
    Ok(())
}

#[test]
fn a_directory_without_the_extents_flag_is_refused_whatever_the_journal_says() -> io::Result<()> {
    let tree = Tree::with_task("extents", "412\n")?;
    let outcome = admit_through(directory(0), || tree.open());

    assert_eq!(
        refusal(outcome),
        Some(Refusal::Ext4ExtentsNotObserved { inode_flags: 0 })
    );
    Ok(())
}

#[test]
fn an_attribute_that_is_missing_or_not_understood_is_not_an_answer() -> io::Result<()> {
    assert_eq!(Tree::create("missing")?.observe()?, None);
    let unknown = ["", "\n", "412", "-1\n", "yes\n", "4 12\n"];
    for (index, task) in unknown.into_iter().enumerate() {
        let tree = Tree::with_task(&format!("unknown-{index}"), task)?;

        assert_eq!(tree.observe()?, None, "{task:?}");
    }
    Ok(())
}

#[test]
fn a_device_whose_name_leads_to_another_device_is_not_named() -> io::Result<()> {
    let tree = Tree::with_task("renamed", "412\n")?;
    fs::remove_file(tree.0.join("class/block/loop3"))?;
    assert_eq!(tree.observe()?, None);
    symlink(
        "../../devices/other/loop3",
        tree.0.join("class/block/loop3"),
    )?;
    assert_eq!(tree.observe()?, None);

    fs::remove_file(tree.0.join("dev/block/7:3"))?;
    assert_eq!(tree.observe()?, None);
    Ok(())
}

#[test]
fn an_unreadable_sysfs_is_refused_with_the_device() {
    let outcome = admit_through(directory(EXTENTS_FLAG), || {
        Err(io::ErrorKind::PermissionDenied.into())
    });

    assert_eq!(
        refusal(outcome),
        Some(Refusal::Ext4JournalUnobserved {
            device_major: MAJOR,
            device_minor: MINOR,
        })
    );
}

/// `openat2` answers `EAGAIN` for a path with `..` below a fixed directory when
/// any rename on the machine races it. Stores rename at every publication.
#[test]
fn a_rename_elsewhere_does_not_disturb_the_observation() -> io::Result<()> {
    let tree = Tree::with_task("renames", "412\n")?;
    let other = tree.0.join("other");
    fs::create_dir(&other)?;
    let ended = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let renames = scope.spawn(|| -> io::Result<()> {
            fs::write(other.join("a"), "")?;
            while !ended.load(Ordering::Relaxed) {
                fs::rename(other.join("a"), other.join("b"))?;
                fs::rename(other.join("b"), other.join("a"))?;
            }
            Ok(())
        });
        let unobserved = (0..20_000)
            .map(|_| tree.observe())
            .filter(|observed| !matches!(observed, Ok(Some(Journal::InUse))))
            .count();
        ended.store(true, Ordering::Relaxed);

        assert_eq!(unobserved, 0);
        renames
            .join()
            .map_err(|_| io::Error::other("the renaming thread panicked"))?
    })
}

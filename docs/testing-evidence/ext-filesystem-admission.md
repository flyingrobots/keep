# Admission of the ext filesystems

This record belongs to [issue #478](https://github.com/flyingrobots/keep/issues/478): ext2 and ext3 were admitted as ext4. It shows what the Linux admission observes on real filesystems. It is not evidence of crash behavior, and it qualifies no kernel. The contract is in [stage recovery](../formats/store/stage-recovery.md#platform-contract); the audit behind it is [filesystem assumptions](filesystem-assumptions.md).

## The laws

[`tests/linux_filesystem_admission.rs`](../../tests/linux_filesystem_admission.rs) has five laws. The first requires that every route admits the filesystem, the second that every route refuses it with a typed profile refusal. The routes are `FilesystemStoreAdmission::initialize` and `reopen`, `FilesystemRecoveryAdmission::reopen`, `FilesystemRecoveryInventoryReader::open` and `FilesystemRetentionSnapshot::load`. For the second law the store is made without platform admission, and the refused initialization has to leave its directory empty. The third runs on ext4: it clears the extents flag of every directory of a store, requires that each route refuses the store, and requires that each route admits a copy in new directories, and the store itself after the flag is set on its directories. The fourth clears the flag of a namespace directory, the only directory that Keep makes in an admitted store, and requires that a second namespace can be published and that every route still opens the store. The fifth runs on ext4 with `inline_data`: a root that has the flag gets no store, what the refused initialization leaves is refused on every route, and so is a store that an earlier version made there.

The filesystem comes from `cargo xtask filesystem-campaign`, for example:

```sh
cargo xtask filesystem-campaign ext2-as-ext4 --required --uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features --test linux_filesystem_admission -- --ignored --exact --nocapture suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route
```

## Results

Run on 2026-12-24 on Linux `7.2.12-orbstack-00394-gbecdd6130068`, arm64, in throwaway privileged containers, as an ordinary user, with e2fsprogs 1.47.0. Before the change, admission let all five ext2 and ext3 filesystems pass and the second law failed on each.

| Filesystem | Mounted as | Outcome on every route |
| --- | --- | --- |
| ext4 | `ext4` | admitted |
| ext4 with an external journal | `ext4` | admitted |
| ext2 | `ext2` | `Ext4ExtentsNotObserved` |
| ext2 | `ext4` | `Ext4ExtentsNotObserved` |
| ext2 made with `-O extents` | `ext4` | `Ext4JournalNotInUse` |
| ext3 | `ext3` | `Ext4ExtentsNotObserved` |
| ext3 | `ext4` | `Ext4ExtentsNotObserved` |
| ext4 made with `-O inline_data` | `ext4` | `Ext4ExtentsNotObserved` |
| ext4 mounted with `noload` | `ext4` | `Ext4JournalNotInUse` |
| ext4 made with `-O ^has_journal` | `ext4` | `Ext4JournalNotInUse` |

The review of this change found the reason for the fifth law. Until then, admission checked the root before the protocol directories existed. On `inline_data`, `initialize` in a directory that had held ten files returned success, and no route opened the store. The law failed on that version with "outgrown root admitted the store".

The external journal and the last two have no campaign kind. They were mounted by hand, so CI does not repeat them. CI runs the others on its hosted runner. The runner's kernel changes from run to run, and each law prints it, so the log of the `Provisioned filesystem campaigns` job says what that run is evidence for. No run so far was on a kernel before 6.18.

Three kinds of ext4 with a journal in use are refused: one made with `-O inline_data` (`Ext4ExtentsNotObserved`), directories without the extents flag on a filesystem upgraded from ext3 (`Ext4ExtentsNotObserved`), and one in an environment that hides `/sys` (`Ext4JournalUnobserved`). The last was run with a tmpfs over `/sys` and in a bubblewrap sandbox without `/sys`.

The upgrade was made with `tune2fs -O extents,uninit_bg,dir_index` and `e2fsck -fyD`. The directories from before had no extents flag and a new one had it. The review of this change ran a store in both: the old one was refused and its copy in a new directory was admitted. So was the old one after `find STORE -type d -exec chattr +e {} +`. The third law clears the flag instead, because the campaign command makes no upgraded filesystem.

## Calibration

Each check was removed or weakened in a copy, one at a time, and a unit law of `src/adapters/linux_ext4_journal_tests.rs` failed: the extents flag, the journal state, the refusal of an unreadable observation, the errors that stay I/O errors, and the comparison of the two links that name the device.

The first version followed those links, and the suite on ext4 refused some stores at random: `openat2` answers `EAGAIN` for a path with `..` when any rename on the machine races it. `a_rename_elsewhere_does_not_disturb_the_observation` lost 1178 of 20000 observations with that version and none now.

With a limit of 5 to 16 open descriptors the writer law fails with the system's "Too many open files" at whichever step runs out, and never with a refusal of the filesystem. With 17 it passes.

## Negative control: functional tests pass on ext2

Revision `a783487f9e7c51577bb673ee392ef81de64e8fb5` admits ext2. On the kernel above, its `catalog_writer` suite passed all 12 laws on an ext2 filesystem, mounted as `ext2` and mounted as `ext4`. The filesystem was provisioned by this repository's campaign command, and the suite was built from that revision:

```sh
cargo xtask filesystem-campaign ext2 --required --uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features --test catalog_writer
```

A platform qualification suite has to judge this case as not eligible, although every functional test passed: ext2 has no journal, and these tests observe no crash. Keep the case when the suite is built.

## Not covered

- Any kernel before Linux 6.18 with the complete set above. A newer kernel with an observation made unavailable does not count as an older kernel.
- An upgraded ext3 filesystem in CI. The third law reaches the same flag another way.

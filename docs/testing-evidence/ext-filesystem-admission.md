# Admission of the ext filesystems

This record belongs to [issue #478](https://github.com/flyingrobots/keep/issues/478): ext2 and ext3 were admitted as ext4. It shows what the Linux admission observes on real filesystems. It is not evidence of crash behavior, and it qualifies no kernel. The contract is in [stage recovery](../formats/store/stage-recovery.md#platform-contract); the audit behind it is [filesystem assumptions](filesystem-assumptions.md).

## The laws

[`tests/linux_filesystem_admission.rs`](../../tests/linux_filesystem_admission.rs) has two laws. One requires that every route admits the filesystem, the other that every route refuses it with a typed profile refusal. The routes are `FilesystemStoreAdmission::initialize` and `reopen`, `FilesystemRecoveryAdmission::reopen`, `FilesystemRecoveryInventoryReader::open` and `FilesystemRetentionSnapshot::load`. For the second law the store is made without platform admission, and the refused initialization has to leave its directory empty.

The filesystem comes from `cargo xtask filesystem-campaign`, for example:

```sh
cargo xtask filesystem-campaign ext2-as-ext4 --required --uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features --test linux_filesystem_admission -- --ignored --exact --nocapture suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route
```

## Results

Run on 2026-12-24 on Linux `7.2.12-orbstack-00394-gbecdd6130068`, arm64, in throwaway privileged containers, as an ordinary user, with e2fsprogs 1.47.0. Before the change, admission let all five ext2 and ext3 filesystems pass and the second law failed on each.

| Filesystem | Mounted as | With the feature request | Safe observations alone |
| --- | --- | --- | --- |
| ext4 | `ext4` | admitted | admitted |
| ext4 with an external journal | `ext4` | admitted | admitted |
| ext4 made with `-O inline_data` | `ext4` | admitted | `Ext4ExtentsNotObserved` |
| ext4, with a tmpfs over `/sys` | `ext4` | admitted | `Ext4JournalUnobserved` |
| ext2 | `ext2` | `0x38`, `0x2` | `Ext4ExtentsNotObserved` |
| ext2 | `ext4` | `0x38`, `0x2` | `Ext4ExtentsNotObserved` |
| ext2 made with `-O extents` | `ext4` | `0x38`, `0x42` | `Ext4JournalNotInUse` |
| ext3 | `ext3` | `0x3c`, `0x6` | `Ext4ExtentsNotObserved` |
| ext3 | `ext4` | `0x3c`, `0x6` | `Ext4ExtentsNotObserved` |
| ext4 mounted with `noload` | `ext4` | `0x3c`, `0x2c2` | `Ext4JournalNotInUse` |
| ext4 made with `-O ^has_journal` | `ext4` | `0x38`, `0x2c2` | `Ext4JournalNotInUse` |

Two numbers mean `Ext4FeaturesMissing` with these compatible and incompatible words. The last column comes from the revision before the feature request was added, on the same kernel. It is not evidence for an older kernel, where production uses those observations.

The external journal, `inline_data`, the covered `/sys` and the last two have no campaign kind. They were mounted by hand, so CI does not repeat them. CI runs the others on its hosted runner, and the law prints the kernel. On 2026-12-24 that was `7.0.0-1024-azure`, x86_64, with the same words as in the third column. It knows the feature request, so CI is no evidence for an older kernel either.

## Calibration

Each check was removed or weakened in a copy, one at a time, and a unit law of `src/adapters/linux_ext4_format_tests.rs` or `src/adapters/linux_ext4_format/linux_ext4_journal_tests.rs` failed: each of the three required features, the restriction of the second way to `ENOTTY`, the extents flag, the journal state, the refusal of an unreadable observation, and the comparison of the two links that name the device.

The first version followed those links, and the suite on ext4 refused some stores at random: `openat2` answers `EAGAIN` for a path with `..` when any rename on the machine races it. `a_rename_elsewhere_does_not_disturb_the_observation` lost 1178 of 20000 observations with that version and none now.

## Negative control: functional tests pass on ext2

Revision `a783487f9e7c51577bb673ee392ef81de64e8fb5` admits ext2. On the kernel above, its `catalog_writer` suite passed all 12 laws on an ext2 filesystem, mounted as `ext2` and mounted as `ext4`. The filesystem was provisioned by this repository's campaign command, and the suite was built from that revision:

```sh
cargo xtask filesystem-campaign ext2 --required --uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features --test catalog_writer
```

A platform qualification suite has to judge this case as not eligible, although every functional test passed: ext2 has no journal, and these tests observe no crash. Keep the case when the suite is built.

## Not covered

- Any kernel before Linux 6.18 with the complete set above. A newer kernel with an observation made unavailable does not count as an older kernel.
- An ext3 filesystem converted to ext4. The audit found that its old directories lack the extents flag, so a store below them is refused.

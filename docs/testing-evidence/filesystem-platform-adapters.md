# Filesystem platform adapter evidence

This is an implementation record, not platform certification. The design is
in [filesystem platforms](../architecture/filesystem-platforms.md) and the
decision in [filesystem platform adapters](../adr/filesystem-platform-adapters.md).

## Claims and status

- Native production storage on default and case-sensitive APFS: **implemented**.
  Process-death evidence below. No power-loss experiment has been run on APFS.
- Linux ext4 admission, authority, and durability laws survive extraction of the
  native boundary: established by the Linux CI jobs on the merge candidate.
- The platform work changed no format and no golden fixture.
- No unsafe code and no new dependency: `Cargo.toml` and `Cargo.lock` are unchanged.

## Native execution

Darwin 27.0.0, arm64, pinned `rustc 1.96.0`, under `scripts/native/check.sh`.

| Check | Default APFS | Case-sensitive APFS |
| --- | --- | --- |
| `cargo test --all-features` (keep package, debug) | 937 passed, 0 failed | 937 passed, 0 failed |
| `cargo xtask durability-crash-matrix` | exit 0 | exit 0 |

Both rows are at `fb355d66`, and CI run 41953913643 reported the same 937 at that
head. Later commits add laws, so a later head has a different count; this table
does not state it.

The volumes are sparse images: default APFS `data` and case-sensitive APFS
`data-cs`, 256 MiB each, selected with `KEEP_NATIVE_DATA_IMAGE`. The worker points
`KEEP_TEST_SCRATCH_ROOT` at the selected image and sets
`KEEP_TEST_EXPECT_APFS_VARIANT`, and the spelling laws fail if the volume is the
other variant. Release-profile tests and the optimized crash matrix run in the
`Native macOS storage (release)` CI job. CI does not run `xtask` tests on macOS;
[local `xtask` tests on macOS](#local-xtask-tests-on-macos) records what a local
run shows.

Two earlier sets of native runs are not counted. One used Homebrew's Rust 1.98
ahead of rustup on `PATH`; the worker now selects the pinned toolchain and asserts
its version. Another claimed both variants, but the test sandbox ignored `TMPDIR`,
so both runs used the default-APFS build image. Independent review found this.

## Spelling oracle

`F_GETPATH` was rejected. With a descriptor retained on `a/HEAD`, a probe of its
hard link reported `b/head` for it, so the name is vnode state, not bound to the
descriptor, and publication uses hard links. Directory listings return the stored spelling, so the check is
byte equality against a listing of the parent.

Calibration with the check disabled, on default APFS:

- `a_foreign_spelling_never_answers_for_a_protocol_name`,
  `a_non_ascii_fold_never_answers_for_a_protocol_name`, and
  `mutation_through_a_foreign_spelling_leaves_the_entry_unchanged` **fail**.
- `darwin_store_spelling` laws **still pass**. Namespace admission independently
  refuses the foreign entry, so those laws do not witness the per-lookup check.

## Single-format store paths

The initialization, marker, admission, and namespace code from ADR-0010 uses the
same exact-name directory as every other path. `darwin_filesystem_tests` pins the
per-lookup check below namespace admission for `FORMAT`, `HEAD`, and a protocol
directory. Those three unit laws are the per-lookup witnesses for these paths.

`tests/darwin_store_spelling.rs` respells `HEAD`, `FORMAT`, and `segments` and
requires the public reader and writer to refuse, and requires initialization to
refuse a root that holds `Format`. As the calibration above shows, namespace
admission refuses those entries first, so these laws witness the public refusal
and not the per-lookup check. No public-route law respells a pool entry, such as
a segment or catalog file name.

## Volume reattachment

Darwin assigns `st_dev` per mount and reuses a freed number. Mounting another
volume in the gap moved a volume from 16777251 to 16777255, with its root inode
unchanged. No record names that number, since
[ADR-0010](../adr/0010-one-storage-format.md) removed the persisted root binding.
`tests/darwin_volume_reattach.rs` still forces the renumbering on a real volume and
requires the store to reopen. Reboot itself has not been exercised.

### A busy detach (#250)

Hosted run 47506801565 failed this law once with
`hdiutil: couldn't eject "disk5" - Resource busy`. The change under test touched
only `xtask`. Other runs that day passed.

`hdiutil detach` unmounts the volume and then ejects the image's device. Each step
reports busy in its own words, observed on Darwin 27.0.1 with a holder this
process created:

| Holder | `hdiutil` reports | State afterwards |
| --- | --- | --- |
| A file or working directory open on the volume | `couldn't unmount "diskN" - Resource busy` | Still mounted |
| The image's device node open, nothing open on the volume | `couldn't eject "diskN" - Resource busy` | Unmounted, image still attached |

The hosted message is the second. A holder of the device node is sufficient to
produce it; that it is the only way to produce it is not shown. The message does
show that the volume had unmounted, which a descriptor held by the law would have
prevented: the law's own handles were released. The writer and the snapshot have
no close method, and dropping them closes their descriptors before the detach. A
handle deliberately leaked in the law fails it with the first message and `lsof`
naming the test process.

Locally the eject refusal names the whole-image device and the unmount refusal
names the synthesized APFS container. The hosted message named `disk5`, and the
hosted runner's device layout is unknown, so the device name does not by itself
confirm which step refused; the wording does.

**Not determined:** which process held the device node on the hosted runner. The
law opens no device node, so the holder was outside it. Spotlight, `fseventsd`
and APFS teardown after the preceding suite's writes are untested guesses. The
refusal did not occur in 70 local runs of the unchanged law from a fresh attach,
30 of them straight after 20 MiB of writes, nor in 25 direct detaches after
40 MiB of writes. The two-message distinction was observed on Darwin 27 and is
assumed, not shown, for the hosted macOS 15.

The harness therefore **mitigates** the refusal and does not remove its cause.
`tests/darwin_volume_reattach/volume_detach.rs` owns the protocol, and
`detach_refusal.rs` the classification:

- Not the busy exit status (16, observed for both busy refusals): fail at once as
  unclassified, with the `hdiutil info` report, whatever state the image is in.
- Unmount refused: fail at once, with the arguments, `hdiutil`'s standard error
  and what `lsof` lists on the mount point. No retry, so a leaked handle cannot
  be waited out.
- Eject refused: ask again by device node until the image is no longer attached,
  or until `EjectWaitBound::LAW` (30 seconds of monotonic time since the first
  refusal) has elapsed, with no sleep. Each refusal is written to standard error
  with `lsof`'s view of the device nodes, so a passing hosted run still shows it.
  `lsof` lists only the runner user's processes; an empty list does not show the
  device was free.

#### The bound was a count, and the hosted runner spent it quickly

Until PR #471 the eject wait stopped after 20 refusals. That count was sized from a local refusal of about 0.3 seconds. On hosted `macos-15` a refused eject returns in about 65 milliseconds, so the 20 refusals lasted about 1.3 seconds. The hosted logs on 2026-12-16 show refusals caused by a holder outside the test process, after the volume had unmounted and with nothing held by the laws: 17 refusals in run 49869771291, 19 in run 49890749747, and 6 in run 49886769161, the last one after a body that held nothing at all. In run 49890417321 the held-device law let go of its own hold after the first refusal, and the device stayed busy for its remaining 19 refusals and two more in the cleanup, about 2.5 seconds in all, so the law failed with `DeviceHeld`. Locally a refusal, including its `lsof` call, took about 0.6 to 0.9 seconds, which is why the count never ran out here.

The bound is now elapsed time. `a_device_held_through_many_quick_refusals_is_waited_out` holds the device for 25 refusals and requires the detach to complete. On the count-bounded harness it failed with `DeviceHeld` after attempt 20. `a_device_held_past_the_wait_bound_fails_the_detach_with_every_refusal` holds the device under a 1-second bound and requires the detach to fail only after that bound, reporting every refusal in order. A mutation that stops at the first refusal fails it after 935 milliseconds.

#### What held the device on the hosted runner

**Not determined, with these findings.** A temporary workflow in PR #471 ran the step 20 times on one hosted runner, with a root `log stream` of the disk daemons, then five more times as root so that `lsof` could list every user's processes.

- Diskarbitrationd approved every eject: each approval response reads `approved`, and the eject then failed in the kernel with `unable to eject /dev/disk5 (status code 0x00000010)`, which is `EBUSY`. So no Disk Arbitration client refused the eject. Something had a device in the image's tree open.
- Spotlight's `mds` is active on the runner and tracks these volumes. It logged `MDSVolume dealloc` for a test volume's device about 1.7 seconds after the 14 refusals in iteration 1 had ended. That timing does not show `mds` as the holder.
- None of the five root runs met an outside refusal, so root `lsof` never saw the holder. The holder is brief: it lasted up to about 2.5 seconds after the unmount, and in most runs it did not appear at all.

Naming the holder needs a refusal that coincides with a privileged sample, which this run did not catch. Every refusal is still reported with `lsof`'s view and `hdiutil`'s arguments and standard error, so a hosted failure keeps its evidence.

Four laws in `volume_detach_laws.rs` hold a device node or a file open and
require this behaviour; they are inert without the occupier image. Another runs
on every macOS run, holds nothing, and requires a failed invocation to report its
arguments and standard error. Another classifies constructed failures and
requires the busy status. With the harness's original unfixed behaviour behind the
same interface, the first three holding laws and the reporting law fail, and the
held-device law prints the hosted message.

Every law that attaches the occupier does so inside
`image_session::with_attached`. It refuses an occupier that is already attached,
naming the image, and releases the image after the body whatever the body
returned, through the same bounded eject wait. The reattachment law checks the
same precondition before it detaches the scratch volume, and asserts only after
the occupier is released. Two laws in `image_session_laws.rs` require a failing
body to leave nothing attached and a pre-attached image to be refused. A panic
inside a body would still skip the release, so bodies return observations and
do not assert.

An independent review ran a background process that opened the occupier's `s1`
device node for about a second each time the image appeared. The first version
of the image laws detached their own images with one unretried call and failed
under it. Reproduced here: with that cleanup, the laws failed 3 runs in 3. After
the change, all nine laws of the test binary passed 12 consecutive runs under
the same holder, which held 68 times and caused 62 reported eject refusals, none
past a second attempt. This is a holder of one second that this user created;
it does not show the bound suffices for the hosted holder. Without the holder,
all nine laws passed 20 consecutive debug runs and 20 consecutive release runs,
each from a freshly attached volume. With the time bound, the hosted runner showed 20 consecutive passes of the step's test command, all ten laws each time, each from freshly created images, in the temporary job `Reattachment step 20 times` of run 49899889710 (PR #471). A revert commit removed that workflow.

Every forced refusal reads the `hdiutil info` report to classify it. One run in
about 80 of the held-file law reported its refusal as unclassified: the report
read after the refusal did not yield the image's devices. It is unexplained. It
did not recur in 95 later local runs, nor in the reviewer's 205 forced refusals.
It fails closed: an unclassified refusal is an error, never a wait, and the error
carries the report it was judged from.

### The renumbering oracle's precondition

`st_dev` is the device node's number: 16777243 is major 1, minor 27, the node of
the mounted volume. An attach was observed to take the lowest free numbers, and
numbers were observed to become free some time after `hdiutil detach` returns.
The law therefore renumbers the volume only if the volume holds the lowest free
numbers when it starts. A second run in place failed 39 times in 40 with "the
volume kept its device number", because the first run leaves lower numbers free.
The hosted job runs the law once per attach. The failed assertion now reports the
occupier's number: lower than the volume's means this precondition was unmet;
higher means the occupier attached before the freed number was reusable, which
has not been observed and is not excluded.

## Laws that remain Linux-only, and why

- tmpfs refusal (`reader_platform_law_tests`,
  `initialization_refuses_an_unsupported_platform_before_any_mutation`): no tmpfs.
  On Darwin, non-APFS refusal uses devfs, at the adapter
  (`filesystems_other_than_apfs_are_refused`) and at the public boundary
  (`initialization_refuses_devfs_at_platform_admission` calls
  `FilesystemStoreAdmission::initialize` on `/dev`). Read-only APFS refusal uses
  the sealed system volume, at the adapter only.
- Raw non-UTF-8 names: APFS refuses to create them.
- `filesystem_retention_fifo_tests`: Rustix omits `mknodat` on Apple targets and
  `std`'s `mkfifo` is unstable. `tests/darwin_fifo_refusal.rs` covers a FIFO at
  `HEAD` only.
- O_PATH directory synchronization and ext4 profile laws: Linux mechanisms.

Two laws left this list:

- `a_writer_lock_cannot_mint_...` was deleted with
  `tests/catalog_platform_admission.rs`. Its successor is the `compile_fail`
  doctest on `FilesystemCatalogPublisher::open`, which shows on every platform
  that a bare writer lock cannot open a publisher.
- `filesystem_catalog_recovery_tests` was compiled only on Linux. The gate is
  removed, and its three laws pass natively on default and case-sensitive APFS.

## Weaker on macOS

- The reader-fence law cannot observe a queued `flock`, because Darwin has no
  `/proc/locks`. It requires that no snapshot escapes for two seconds, so a late
  child can weaken it but cannot falsely fail it.
- Isolated laws use `ulimit -t` where Linux uses wall-clock `timeout`.

## Known refusal: Finder metadata

Finder can write `.DS_Store` into a folder it displays. The namespace admits no
entry it cannot account for, so the store then refuses until that file is removed.
`a_finder_metadata_file_in_the_root_refuses_until_it_is_removed` pins this. It
fails closed and loses nothing, but an operator browsing a store in Finder will
hit it, and whether to tolerate the name is an owner decision.

## Crash matrix scope

The matrix uses repository entry points that skip the production platform probe,
as it does on Linux. It exercises the protocols and the spelling boundary on APFS,
and separate public laws exercise production admission.

## Parent scan cost

One release-mode run on the default APFS image, 200 opens of one existing file, using
an unrepeated throwaway test. The cost grows with the directory, as expected.

| Directory entries | Plain open | With spelling check |
| --- | --- | --- |
| 10 | 25 µs | 74 µs |
| 1,000 | 9 µs | 282 µs |
| 10,000 | 11 µs | 475 µs |
| 50,000 | 17 µs | 3.4 ms |

This is the per-open overhead only, not a store workload.

## Not measured

- `F_FULLFSYNC` durability. A successful call is not proof that hardware honored
  it.
- A network volume, or a non-APFS volume other than devfs, at the public
  boundary.
- A read-only APFS volume at the public boundary.

## Local `xtask` tests on macOS

CI runs `xtask` tests on Linux only, and Linux passing clears no macOS-only
cause. A local run under `scripts/native/check.sh`'s environment at `fb355d66`
failed nine `xtask` laws:

- **Two, diagnosed by experiment and fixed on this branch.**
  `terminal_interrupt_terminates_the_isolated_descendant_group` and
  `cleanup_terminates_the_entire_child_process_group`, in
  `bounded_process::process_group`. The runner's scratch directory is a long
  path, and the laws' Unix socket path exceeded the 104-byte `sun_path` bound on
  macOS, so the child exited before it was ready. With short names both pass
  natively. `ProcessGroup` was not at fault. This matters because the crash
  matrix terminates its children through the same `ProcessGroup`.
- **One, a missing tool.** `external_oracle_agrees_on_the_identity_preimage`
  needs the `b3sum` binary, which is not installed on this machine. It fails
  the same way on unchanged `main`.
- **Six, caused by the runner, read from their messages.** Five `cli_contract`
  laws and `successful_verification_runs_every_documentation_tool_silently`.
  The runner sets ambient `CARGO_*` build settings that the tool refuses, and
  its sandbox denies writes outside its images. One law's message names the
  refused setting, one reports `PermissionDenied`, and four report only a
  failed command. None has been re-run without those two conditions.

## Runner bounds

Compilation and test output stays on the reusable 1.5 GiB `build` image, 353 MiB
used after a clean run. Each data image stayed under 7 MiB used, and logs total
1.9 MiB. The sandbox denies network except local Unix sockets, which the process
laws need, and denies writes outside the build and selected data images.

The runner watches only its own process group, so a law that starts its own group
is bounded by that law's watchdog, not by the runner.

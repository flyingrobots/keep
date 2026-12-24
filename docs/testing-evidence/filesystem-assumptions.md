# Filesystem assumptions

This is an audit record, not platform certification. It lists what Keep assumes about the filesystem that holds a store, whether each assumption holds on Btrfs with default settings, and whether production code can observe it. It answers [issue #479](https://github.com/flyingrobots/keep/issues/479). It changes no code and qualifies no filesystem.

Subject: `src/adapters/` at `a783487f9e7c51577bb673ee392ef81de64e8fb5`. Line numbers are only valid at that revision. The design behind the current checks is in [filesystem platforms](../architecture/filesystem-platforms.md).

## Conclusions

- **Admission identifies a type number, not a journaled ext4.** The type number `0xef53` is shared by ext2, ext3 and ext4. Every other property that Keep needs from ext4 is assumed.
- **Neither lead from [#478](https://github.com/flyingrobots/keep/issues/478) is sufficient.** An ext2 filesystem can carry the extents flag, and an ext4 filesystem with an external journal is missing from the journal listing under its own name. The listing is also not tied to the open descriptor.
- **The `has_journal` feature bit is not sufficient either.** A writable ext4 mounted with `noload` keeps the bit and runs without a journal. A sufficient test exists: `has_journal` together with `recover`, both read from the open descriptor. It needs Linux 6.18.
- **On default Btrfs, every operation Keep uses gave the result Keep expects** in one writable subvolume. The current checks would miss a read-only snapshot, which a sufficient observation exists for. Their device comparison would refuse a nested subvolume among the directories they check.
- **No runtime check can observe crash behavior.** Durability, the atomicity of a rename across a crash, and honest device flushes need a campaign for each named configuration.
- **Recommendation: for predicates, as conditions inside named profiles.** A filesystem that satisfies the predicates but belongs to no qualified profile is refused. A missing or unknown observation is a refusal.

## How to read the evidence

Three questions stay separate in this record:

| Question | Example | What can answer it |
| --- | --- | --- |
| **Identity**: which driver and format is this? | "The type number is `0xef53`" | An observation at run time |
| **Configuration**: which features and options are active? | "A journal is in use" | An observation at run time, when the kernel reports it |
| **Behavior**: what happens after an operation, an error or a crash? | "A synchronized rename survives power loss" | Only an experiment, and only for the configuration it ran on |

Each claim carries one of these labels:

- **Probe**: observed in this audit or in the earlier work that #478 and #479 record.
- **Source**: read in the named source at the named version.
- **Inferred**: concluded from the other two, or from general knowledge of the interface. Nothing in this audit tested it.

Probes ran on 2026-12-23 on Linux `7.2.12-orbstack-00394-gbecdd6130068`, arm64, in throwaway privileged containers, with loop-mounted images. Observations were made as user 1000 without capabilities. Tools were e2fsprogs 1.47.0 and btrfs-progs 6.2. Keep was built with all features on Rust 1.100.1. Kernel sources are upstream tag [`v7.2.12`](https://github.com/gregkh/linux/tree/v7.2.12). The probed kernel carries vendor patches, so a **source** claim describes upstream and a **probe** claim describes the vendor build.

## Assumptions

Each assumption has an identifier that the [call sites](#call-sites) use. "Observable" asks whether production code can establish the assumption from an open descriptor.

| ID | Keep assumes | ext4 | Btrfs with defaults | Observable |
| --- | --- | --- | --- | --- |
| A1 | The type number identifies a filesystem whose behavior is known | **False**. ext2 and ext3 share it (probe) | Btrfs has its own number, `0x9123683e` (probe) | Partly. See [identity](#identity-and-configuration-of-ext4) |
| A2 | `statvfs` reports a store that cannot be written | **Incomplete**. It misses a filesystem stopped by an error (probe) | **False** for a read-only snapshot (probe) | Yes, with another observation |
| A3 | A lookup matches the exact bytes of a name | Holds without the casefold flag (source) | Holds. Two spellings made two files (probe). Btrfs has no casefold feature (inferred) | ext4: the inode flag. Btrfs: from its identity |
| A4 | Equal device and mount numbers mean one filesystem for links and renames | Holds (probe with a bind mount: other mount, same device) | Holds. A nested subvolume has the same mount number and another device number (probe) | Yes |
| A5 | Device and inode numbers name one object while a handle to it is open | Holds (inferred) | Holds within one subvolume. A file and its snapshot copies share the inode number and differ in device number (probe) | The numbers yes. Their uniqueness is a contract |
| A6 | Lookup under a directory handle stays below it and follows no final symbolic link | Holds. Kernel lookup, not the filesystem, enforces it (source) | Same | Refusals are visible for each call |
| A7 | `O_CREAT` with `O_EXCL` creates or fails, never opens | Holds (inferred) | Holds (inferred from Keep's laws, which never ran on admitted Btrfs) | No |
| A8 | A hard link creates the name or fails with "exists". It never replaces | Holds (probe) | Holds in one subvolume (probe). Across subvolumes or snapshots it fails with `EXDEV` (probe) | Subvolume yes. Behavior no |
| A9 | A rename replaces the target in one step, also across a crash | Holds while running (probe). Across a crash it needs the journal (inferred) | Holds while running (probe). Across a crash: not demonstrated | No |
| A10 | A successful file sync makes earlier writes durable, and a failed one is reported | Needs a device that honors flushes, and barriers left on | Same. Not demonstrated | Barriers partly. Durability no |
| A11 | A successful directory sync makes its earlier entry changes durable | With a journal it forces a commit. Without one it writes inodes and buffers with no transaction (source) | Succeeds (probe). It logs or commits a transaction (source). Not demonstrated across a crash | No |
| A12 | `flock` excludes every other cooperating process that has the same object open | Holds, also through a bind mount (probe) | Holds, also through a second mount with another mount number (probe). A snapshot is another object with an independent lock (probe) | By trying it. One host only |
| A13 | Reads return the written bytes, and the reported length is exact | Holds (inferred) | Holds (inferred) | Keep verifies length and content |
| A14 | A directory listing is complete and says what kind each entry is | The kind is **absent** without the `filetype` feature (probe, source) | The kind was present in every listing probed (probe) | Yes. An unknown kind is visible |
| A15 | Removing one name leaves other hard links intact | Holds (inferred) | Holds (inferred) | No |

### Sync on Btrfs and ext4

- **ext4 with a journal.** `ext4_sync_file` forces a journal commit for a directory, and commits the inode's transaction for a file ([`fs/ext4/fsync.c`](https://github.com/gregkh/linux/blob/v7.2.12/fs/ext4/fsync.c), source).
- **ext4 without a journal.** The same function takes `ext4_fsync_nojournal`. It writes the inode and its buffers, and it synchronizes parent directories only for a newly created entry (source). No transaction joins the two sides of a rename. That is the open question of [#477](https://github.com/flyingrobots/keep/issues/477).
- **Btrfs.** `btrfs_sync_file` writes a tree log or commits the transaction ([`fs/btrfs/file.c`](https://github.com/gregkh/linux/blob/v7.2.12/fs/btrfs/file.c), source). Keep's sequence is link, sync the pool directory, unlink, sync the staging directory. Whether that sequence survives power loss on Btrfs is not established here.
- **A sync that failed once.** Published experiments report that ext4 can mark a page clean after a failed write, so a later sync can succeed without the data ([Rebello et al., USENIX ATC 2020](https://www.usenix.org/conference/atc20/presentation/rebello)). Keep's recovery rereads a stage and then synchronizes it, and the reread can come from memory. That this affects Keep is **inferred**. It was not probed.

The first version of this record said that three of the files below were missing in an unprivileged container. It did not say which container that was. On 2026-12-24 a default Docker container showed all three while another container had an ext4 filesystem mounted, as root and as user 1000. Without such a mount there is nothing for them to show.

## Observations

Each row says what one observation establishes and what it does not. An observation describes the moment it is made. None of them prevents a later change.

### Identity and configuration of ext4

| Observation | Establishes | Does not establish |
| --- | --- | --- |
| `fstatfs` type `0xef53` | The ext family | ext2, ext3 or ext4. A journal |
| Extents inode flag | This inode uses extents, so the filesystem had the feature when the inode was made (source, `fs/ext4/ialloc.c`) | A journal. That other inodes use extents. Its absence does not rule out ext4: a filesystem upgraded from ext3 had it on a new directory and not on its root (probe) |
| Name in `/proc/fs/jbd2` | A journal is loaded for the device with that name, in this view of `/proc` | Any link to the open descriptor. An external journal is listed under the journal device, so the filesystem's own name is missing (probe). A default Docker container lists it too (probe, 2026-12-24) |
| Superblock feature `has_journal` | The filesystem has a journal it can use | That this mount uses it. With `noload` the feature stays and no journal runs (probe) |
| Features `has_journal` and `recover`, on a writable mount | **A journal is in use.** A writable mount sets `recover` only when a journal is loaded, and a writable `noload` mount refuses when it is already set (source, `fs/ext4/super.c`) | That the journal is healthy, or which data mode it uses. A frozen filesystem clears the bit, so it would refuse (source) |
| `/sys/fs/ext4/<device>/journal_task` | A journal is in use. It read `<none>` for ext2, for `noload` and without a journal, and a number for ext3, ext4 and an external journal (probe) | A link to the descriptor. The device name comes from `st_dev` through `/sys/dev/block`. A default Docker container shows it while the filesystem is mounted (probe, 2026-12-24); an environment without `/sys` does not |
| Driver name in `mountinfo` | Which driver name the mount used | The features. ext2 mounted as `ext4` reads `ext4` (probe) |
| Options in `mountinfo` | Options that differ from the superblock's defaults | The options in effect. With `data=writeback` and `nobarrier` stored as defaults, it showed only `rw` (probe) |
| `/proc/fs/ext4/<device>/options` | The options in effect, including those defaults (probe, source) | A link to the descriptor. A default Docker container shows it too (probe, 2026-12-24) |

The superblock features come from `EXT4_IOC_GET_TUNE_SB_PARAM`. It works on the open directory, needs no capability (source, probe), and copies the features of the mounted superblock. Upstream has it from v6.18 and not in v6.17 (source).

The observations for each kind of filesystem, all by probe as user 1000. All were mounted as `ext4`:

| Filesystem | `has_journal` | `recover` | `extents` | Root extents flag | Listed journal | Journal in use |
| --- | --- | --- | --- | --- | --- | --- |
| ext2 | no | no | no | no | no | no |
| ext2 made with `-O extents` | no | no | yes | **yes** | no | no |
| ext3 | yes | yes | no | no | yes | yes |
| ext3 given extents | yes | yes | yes | **no** | yes | yes |
| ext4 | yes | yes | yes | yes | yes | yes |
| ext4 with an external journal | yes | yes | yes | yes | **no** | yes |
| ext4 without a journal | no | no | yes | yes | no | no |
| ext4 mounted with `noload` | **yes** | no | yes | yes | no | no |

"Journal in use" is what `journal_task` reported, except for the two filesystems changed by hand. For those it follows from the features and the options listing.

### Writability

| Observation | Establishes | Does not establish |
| --- | --- | --- |
| `fstatvfs` without the read-only flag | Neither the mount nor the superblock is marked read-only (source, `fs/statfs.c`) | That writes work. It missed a read-only Btrfs snapshot and an ext4 filesystem stopped by an error (probe) |
| Btrfs `GET_SUBVOL_INFO` flags | Whether the subvolume is read-only. It answered from the root and from a directory below it (probe). Upstream has it from v4.18 (source) | Writability of the mount |
| Btrfs `SUBVOL_GETFLAGS` | The same, at the subvolume root only | Anything below the root, where it returns `EINVAL` (probe) |
| A successful sync during admission | The filesystem accepted a sync at that moment | That it can write |

On ext4 after an error, the sync at `filesystem_platform_profile.rs:63` made Keep refuse with "Read-only file system" (probe). That sync therefore covers a case that `statvfs` misses, and no comment says so. It does not cover a read-only Btrfs snapshot: a sync there succeeded (probe). If only the Btrfs type number were added to the current checks, `reopen` would find nothing wrong before its first write (inferred).

### Place and object

| Observation | Establishes | Does not establish |
| --- | --- | --- |
| `st_dev` from `statx` | On ext4 the block device. On Btrfs the subvolume, through a number allocated at run time (source, `fs/btrfs/inode.c`) | On Btrfs, which filesystem. `mountinfo` showed `0:57` where `st_dev` was `0:64` (probe), so a mount must be found by mount number |
| `stx_mnt_id` | Which mount the lookup went through | One subvolume: a nested one has the same number (probe). One object: two mounts of one subvolume differ (probe) |
| `stx_subvol` | Which Btrfs subvolume, from Linux 6.10 (source) | Which filesystem. ext4 did not report it (probe) |
| Inode number 256 | Consistent with a Btrfs subvolume root (probe) | A subvolume root. ext4 can also use the number (inferred) |
| `st_dev` and `st_ino` equal twice | The same object, while a handle keeps it alive | The same content. Across two mounts of different snapshots, only the device number tells copies apart (probe) |
| Btrfs `FS_INFO` device count | How many devices the filesystem has. It needs no capability (probe) | Which redundancy profile is used |

### Copy-on-write

Copy-on-write is a property of each file on Btrfs. A mount option does not settle it. All rows are by probe:

| Case | Result |
| --- | --- |
| `chattr +C` on an empty file | The file has the no-copy-on-write flag |
| `chattr +C` on a file with data | The command succeeds and the flag stays **absent** |
| `chattr +C` on a directory | New files and new directories in it inherit the flag |
| A flagged file moved, then linked, into an ordinary directory | Both names show the flag |
| Mount with `nodatacow` | A new file has the flag. Existing directories do not, so inspecting directories misses it |
| Control: `chattr +C` on ext4 | "Operation not supported" |

Turning off copy-on-write also turns off data checksums for that file (source, `fs/btrfs/inode.c`). `FS_IOC_GETFLAGS` shows the first. No inode flag shows a mount that has only `nodatasum` (source), so the mount options are needed as well.

A profile that promises copy-on-write must therefore check three things: the filesystem's options, the flag on every protocol directory, and the flag on each new stage file before its first write. A flagged stage keeps its flag when Keep links it into a pool.

## Predicates that cannot be observed

| Predicate | Why | Recommendation |
| --- | --- | --- |
| A synchronized change survives power loss | Behavior, not configuration | Require a crash campaign for each profile. Defer Btrfs until one passes |
| Rename and link are atomic across a crash | Same | Same. Decide [#477](https://github.com/flyingrobots/keep/issues/477) on that evidence |
| The device honors flushes | No interface reports it truthfully | Keep it as a stated deployment condition |
| No other host uses the device | `flock` covers one host | Keep it as a stated deployment condition |
| The data mode and barriers of ext4, from a descriptor | `mountinfo` hides stored defaults. The complete list is reachable only by device name | Observe through `/proc/fs/ext4` and refuse if it is missing, or narrow the profile's claim to say that it does not check them |
| A journal in use, before Linux 6.18, from a descriptor | The superblock request does not exist | Use `journal_task`, or refuse older kernels. This is a decision for the owner |
| Data checksums on for one Btrfs file | No inode flag for `nodatasum` alone | Refuse a mount with `nodatasum`, `nodatacow` or `nobarrier` in `mountinfo`. A file made under an earlier mount stays unknown, so narrow the claim to files the current mount creates |
| The profile holds later | Another process can mount over a directory or change a flag | Keep the condition of exclusive local administration |

## Routes that skip the profile

These routes open a store without admitting a filesystem. They also accept a symbolic link in the selected path.

| Route | Build | Opens at | Consequence |
| --- | --- | --- | --- |
| `FilesystemCatalogSnapshot::load` | Production | `catalog_restart_io.rs:14` | Reads a store on any filesystem |
| `FilesystemCatalogSnapshot::load_for_verification` | Production | `catalog_restart_io.rs:14`, through `verification_ingress.rs:59` | Same |
| `FilesystemWriterLock::try_acquire` | Production | `filesystem_writer_lock.rs:78` | Creates, locks and syncs `writer.lock` on any filesystem. It gives no authority to publish |
| `FilesystemStoreAdmission::initialize_unchecked_for_repository_tasks` and `initialize_observed_for_repository_tasks` | Tests and `repository-tasks` | `filesystem_store_admission.rs:194` | Full writer authority |
| `FilesystemStoreAdmission::reopen_unchecked_for_repository_tasks` | Tests and `repository-tasks` | `filesystem_store_admission.rs:143` | Full writer authority |
| `FilesystemRecoveryAdmission::reopen_unchecked_for_repository_tasks` | Tests and `repository-tasks` | `filesystem_recovery_admission.rs:60` | Recovery authority |
| `FilesystemRecoveryInventoryReader::open_unchecked_for_repository_tasks` | Tests and `repository-tasks` | `filesystem_recovery_inventory_reader.rs:77` | Reads only |

The routes that admit a profile are `FilesystemStoreAdmission::initialize` and `reopen`, `FilesystemRecoveryAdmission::reopen`, `FilesystemRecoveryInventoryReader::open`, and `FilesystemRetentionSnapshot::load` and `load_for_verification`.

The crash matrix in `xtask/src/durability_crash_matrix` opens stores only through routes in this table. A pass there says nothing about admission. A Btrfs campaign must enter through `initialize` and `reopen`, or show separately that they admit the same root.

## Gaps in the current checks

| Gap | Evidence |
| --- | --- |
| ext2 and ext3 are admitted as ext4 | Known, [#478](https://github.com/flyingrobots/keep/issues/478) |
| ext4 mounted with `noload` is admitted. A rule based on the extents flag or on `has_journal` would still admit it | Observations by probe. Admission follows from the code (inferred) |
| ext4 without the `filetype` feature is admitted, and its retention then fails | Probe. `initialize` and `reopen` admitted it, and 86 of the 240 library tests that match `retention` failed. On default ext4 all 240 passed. The cause is `DirEntry::file_type` at `filesystem_retention_namespace.rs:88` and `:167`, which gets an unknown kind. It refuses valid stores and does not accept invalid ones |
| A namespace directory below `retention/roots` is never profiled | Probe. With tmpfs mounted on one such directory, `reopen` admitted the store. With tmpfs on `retention/manifests`, it refused. `filesystem_platform_profile.rs` checks the root and nine fixed directories |
| Protocol directories are opened again by name after the profile check | Source. `filesystem_catalog_stages.rs:55` to `:58`, `filesystem_store_admission.rs:235` to `:237` and `filesystem_recovery_inventory_reader.rs:94` to `:98`. A mount placed in between is not seen. Exclusive administration excludes it, but the code does not detect it |
| ext4 options that weaken durability are accepted | Source. No production code reads mount options |

The same 240 tests also passed on ext4 without a journal. As with ext2, passing functional laws is not evidence of crash behavior.

## Admission by capability

**The question.** Should admission be a set of predicates over what the filesystem reports, with named profiles as implementations that are each qualified on their own?

**Recommendation: yes, with one restriction.** Predicates decide whether a filesystem *matches* a profile. Only a named profile that passed its own campaign can *admit* it. Satisfying Keep's needs without matching a qualified profile is a refusal.

A profile then has three parts:

1. **Needs.** Predicates that Keep's protocol requires, each naming the assumption it serves. For ext4: writable, exact names, one mount and device, a journal in use, entry kinds reported.
2. **Scope.** Predicates that keep the filesystem inside what the campaign tested. For ext4: the `extents` feature. Keep does not need extents. The feature separates ext4 from ext3, which no campaign has covered. The kernel itself separates the formats by features (`ext3_feature_set_ok` in `fs/ext4/super.c`, source).
3. **Evidence.** The campaign, with its kernel, configuration and result.

Every predicate has three results: satisfied, violated, or unknown. Violated and unknown both refuse, with different typed errors. An error from the kernel, a missing file, an unreported field and an unrecognized value are all unknown. No caller can supply or override a result.

**The strongest case against.** The properties that matter most cannot be observed. Every predicate here can hold on a filesystem that loses a synchronized rename. ext2 shows the danger: it passed all 12 catalog writer laws and lacks the journal. A capability interface invites the next contributor to add a filesystem by satisfying predicates and to treat that as support. It also makes Keep depend on kernel interfaces that arrive in different versions, so the same disk is admitted on one kernel and refused on another. A short list of type numbers is easier to audit and harder to misread.

**Why the recommendation stands.** The list of type numbers has already failed. It admitted ext2 under a profile that names ext4, because it stated an identity and hid the needs behind it. Written as a predicate, "a journal is in use" would have exposed the gap. The restriction answers the main objection, since predicates alone never admit. The cost in kernel versions is real. It is a refusal with a reason, not a silent acceptance.

**What would change it.** If the only predicates that Keep can observe on supported kernels are type numbers, the machinery earns nothing. Keep the list and narrow what the profile claims.

### Predicates for each candidate

| Profile | Predicates that can be observed | Still required |
| --- | --- | --- |
| `linux-ext4` | Type `0xef53`; superblock features `has_journal`, `recover`, `extents` and `filetype`; no casefold flag; writable; same device and mount for every directory, including retention namespaces | An owner decision on kernels before 6.18, and on data mode and barriers |
| `linux-btrfs`, with defaults | Type `0x9123683e`; one device; subvolume not read-only; same device and mount for every directory; no `nodatacow`, `nodatasum`, `nobarrier`, `degraded` or `rescue` option; no no-copy-on-write flag on any directory or new stage | A crash campaign. **Defer the profile until it passes** |
| ext4 without a journal | Features without `has_journal` | [#477](https://github.com/flyingrobots/keep/issues/477). Refuse until decided |

Requiring the superblock request would refuse every ext4 store on a kernel before 6.18, including stores that Keep admits today. `journal_task` exists in v5.4 and not in v4.19 (source), but it depends on `/sys` and on a device name.

## Call sites

The tables cover the production code under `src/adapters/`. Each number is a line that makes a filesystem call, directly or through a wrapper. Paths are relative to `src/adapters/`. Test files are excluded: their calls build fixtures and are not assumptions that Keep makes.

### How the sites were found

1. List the files with `git ls-files 'src/adapters/*.rs'`: 636 files. Remove tests, fixtures and sandboxes. 513 remain.
2. Confirm the possible sources of a call. In `src/`, only `src/adapters/` names `cap_std`, `cap_fs_ext` or `rustix`. Nothing names `libc` or `nix`.
3. Search those files for each method of `cap_std::fs::Dir`, `File`, `Metadata` and `DirEntry` that Keep uses, for `Read`, `Write` and `Seek` methods, and for each `rustix::fs` function. This gives 266 lines in production code.
4. Remove by hand the lines that are not calls: in-memory `entries()`, option builders such as `.read(true)`, and formatting of names.
5. Search for callers of the wrappers in the next table, and add those lines.

A search by name can miss a call that a macro or a new method name hides. The compiler did not check this list.

### Wrappers and the system calls they reach

Read in cap-primitives 4.0.3, rustix 1.1.6 and the Rust standard library.

| Wrapper | System call | Note |
| --- | --- | --- |
| `Dir::open_ambient_dir` | `openat` with `O_PATH` and `O_DIRECTORY` | Follows symbolic links |
| `Dir::open_with`, `open_dir_nofollow` | `openat2` with `RESOLVE_BENEATH` | Walks each component if the kernel lacks `openat2` |
| `Dir::symlink_metadata` | `fstatat` or `statx` without following | |
| `Dir::dir_metadata`, `File::metadata` | `fstat` or `statx` | |
| `Dir::entries` | `openat` of `.`, then `getdents64` | `file_type` returns the listed kind. An unknown kind is **not** looked up |
| `Dir::create_dir`, `remove_file` | `mkdirat`, `unlinkat` | |
| `Dir::hard_link`, `rename` | `linkat`, `renameat` | No flags |
| `File::sync_all` | `fsync` | `F_FULLFSYNC` on macOS |
| `File::try_lock`, `rustix::fs::flock` | `flock` | |
| `synchronize_directory` | `openat2` of `.`, `fstat`, `fsync` | |
| `link_without_replacement` | `linkat` | "Exists" is admitted, and the caller verifies the bytes |
| `verify_named`, `read_exact_*`, `open_regular` | `openat2`, `fstat`, `fstatat`, `read` | Identity and length are checked around the read |

### Admission and handles

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `linux_filesystem.rs` | 16 `openat2`; 27 clone; 55 `fstatfs`; 56 `fstatvfs`; 57 inode flags; 58 `statx`; 93 device number | A1, A2, A3, A4, A6 |
| `darwin_filesystem.rs` | 22, 27, 30 `openat`; 39 `fstatfs`; 44, 45 device number, also used as the mount number | A1, A2, A4, A6 |
| `filesystem_platform_profile.rs` | 43 open root; 63 sync; 74, 75, 77, 78 open directories | A2, A4, A6, A11 |
| `filesystem_directory.rs` | 31, 35, 46 handle conversion and clone; 42 ambient open; 50 metadata; 54 list; 63 open; 68 metadata of a name; 73 open directory; 78 create directory; 83 unlink; 94 link; 105 rename; 62, 67, 72, 77, 82, 92, 93, 103, 104 exact-name check; 123 the check itself | A3 to A9, A14, A15 |
| `filesystem_entry_spelling.rs` | 24 metadata of a name; 29, 30 list. Compiled on macOS only | A3, A14 |
| `sync_capable_directory.rs` | 20 open; 21 metadata; 30 handle conversion | A6 |
| `filesystem_store_admission.rs` | 60, 122 admit profile; 143, 194 ambient open; 157, 232 clone; 234 namespace; 235, 236, 237, 254 open directories | A3, A4, A6 |
| `filesystem_store_namespace.rs` | 108, 111, 113, 116 open directories; 137, 146, 197, 202 metadata of a name; 155, 163 list | A3, A6, A14 |
| `filesystem_namespace_refusal.rs` | 92 metadata of a name | A3 |
| `filesystem_format_marker.rs` | 23 exact read | A5, A13 |

### Exact records and locks

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `filesystem_exact_record.rs` | 30, 36, 185 metadata; 54, 55 device and inode; 190, 210, 280 read; 207, 208, 215, 216 metadata around a read; 221 absence; 238 link; 164, 179, 206, 248, 255 open | A5, A6, A8, A13 |
| `filesystem_writer_lock.rs` | 33, 117 metadata; 44, 45 device and inode; 78 ambient open; 94 sync; 124, 136 handle conversion and clone; 141 `openat`; 159 `flock` on the root; 170 lock on the file; 182, 217 open; 205 exclusive create | A5, A6, A7, A10, A12 |
| `retention/reader_fence.rs` | 45 open; 48 shared `flock`, blocking; 55, 56 metadata | A5, A12 |
| `reader_fence_refusal.rs` | 58 kind; 73 to 76 device and inode comparison, from metadata already read | A5 |
| `store_initialization/initialization_reader_fence.rs` | 28 exclusive create; 33, 34 metadata of a name; 36 directory sync | A7, A11 |

### Initialization

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `store_initialization/initialization_entries.rs` | 35 exclusive create; 36, 58 identity; 37, 38 write; 73 sync; 83 link; 96, 112 unlink; 97, 113 absence; 102 verify; 114, 143, 148 directory sync; 123 clone; 124, 131, 132 open directory; 126 create directory; 133, 134 list | A5 to A8, A10, A11, A13 to A15 |
| `store_initialization/initialization_execution.rs` | 71, 114 acquire lock; 112 clone; 116 directory sync; 155, 157, 169, 171 sync steps | A10 to A12 |
| `store_initialization/initialization_marker_link.rs` | 46, 61 verify; 73, 74 metadata of a name | A5, A8, A13 |
| `store_initialization/initialization_observation.rs` | 120, 122, 203, 229, 246 metadata of a name; 142, 152 open directories; 154, 155, 261, 262 list; 206 open; 207 metadata; 218 read | A3, A6, A13, A14 |

### Catalog reads and publication

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `catalog_restart_io.rs` | 14 ambient open; 27 open; 30 metadata; 67, 81 read | A6, A13 |
| `catalog_restart_loader.rs` | 30 ambient open; 31 namespace; 73 metadata of a name; 96, 154 open; 110, 168 read; 149, 179 open directories | A3, A6, A9, A13 |
| `catalog_restart_segments.rs` | 61 open; 88 read | A6, A13 |
| `filesystem_catalog_artifact.rs` | 25 exclusive create; 29, 30, 31 directory sync; 43, 82 open; 59, 98 read | A6, A7, A11, A13 |
| `filesystem_catalog_stages.rs` | 55, 56, 57, 58 open directories | A4, A6 |
| `filesystem_catalog_publisher.rs` | 80 clone | A6 |
| `filesystem_segment_stage.rs` | 36 exclusive create; 58, 62 write; 68 sync | A7, A10 |
| `segment_stage_write.rs`, `staged_segment.rs`, `observed_segment_stage.rs` | `segment_stage_write.rs` 18 write; `staged_segment.rs` 115, 125, 211 flush, 116, 126, 217 sync; `observed_segment_stage.rs` 38 write, 64 flush, 74 sync. All go through the stage port | A10 |
| `filesystem_catalog_segment.rs` | 12, 30 verify; 18 link; 39, 49 directory sync; 45 unlink | A8, A11, A13, A15 |
| `filesystem_catalog_catalog.rs` | 15 exclusive create; 30, 34 write; 38 sync; 47, 64 verify; 52 link; 72, 82 directory sync; 78 unlink | A7, A8, A10, A11, A13, A15 |
| `filesystem_catalog_head.rs` | 15 exclusive create; 30, 34 write; 38 sync; 48 load; 78 rename; 86 directory sync | A7, A9, A10, A11, A13 |
| `filesystem_catalog_current.rs` | 24 load; 79, 132 metadata of a name; 90, 98 absence; 120 list | A3, A14 |

### Catalog recovery

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `filesystem_recovery_admission.rs` | 42 admit profile; 60 ambient open | A1 to A4, A6 |
| `filesystem_recovery_inventory_reader.rs` | 55 admit profile; 56, 78 namespace; 77 ambient open; 94, 98 open directories | A1 to A4, A6 |
| `filesystem_recovery_inventory_scan.rs` | 18, 45, 67 list | A14 |
| `filesystem_recovery_namespace.rs` | 27 open directory; 30 identity; 42, 52 metadata of a name | A5, A6 |
| `filesystem_recovery_stage.rs` | 23, 24 device and inode; 52 sync; 82 seek; 107, 127, 159, 198, 239 open; 207, 224, 242 metadata | A5, A6, A10, A13 |
| `filesystem_recovery_stage_materialization.rs` | 17, 137 seek; 53, 55, 92 read; 122 metadata | A13 |
| `recovery/recovery_stage_fingerprinter.rs` | 77 read | A13 |
| `filesystem_recovery_segment_stage.rs` | 31, 35 write; 41 sync | A10 |
| `filesystem_recovery_segment_resume_storage.rs` | 79, 95 verify the stage | A5 |
| `filesystem_recovery_stage_completion_pool.rs` | 28, 156 absence; 39 verify; 79 directory sync; 143 link | A5, A8, A11 |
| `filesystem_recovery_stage_completion_storage.rs` | 60 directory sync | A11 |
| `filesystem_recovery_stage_discarder.rs` | 44 clone | A6 |
| `filesystem_recovery_stage_discard_storage.rs` | 30 directory sync; 50, 122 verify; 125 unlink; 134 absence | A5, A11, A15 |
| `filesystem_recovery_stage_sync.rs` | 40 metadata of a name; 51 open; 58 sync | A5, A10 |
| `filesystem_recovery_next_head_candidate.rs` | 21 load; 55 sync | A10, A13 |
| `filesystem_recovery_next_head_finalizer.rs` | 49 clone | A6 |
| `filesystem_recovery_next_head_finalization_storage.rs` | 56 rename; 68 directory sync; 76 load; 118 absence | A9, A11, A13 |

### Retention

| File | Lines and calls | Relies on |
| --- | --- | --- |
| `retention/filesystem_retention_authority.rs` | 65 clone | A6 |
| `retention/filesystem_retention_catalog.rs` | 32, 74 exact read; 70 open directory | A6, A13 |
| `retention/filesystem_retention_closure_admission.rs` | 30 load | A13 |
| `retention/filesystem_retained_evidence.rs` | 63, 119 exact read; 88 open directory; 90 metadata of a name | A6, A13 |
| `retention/filesystem_retention_current.rs` | 106, 115, 207, 252, 299 exact read; 204, 238 open directories; 241 metadata of a name | A6, A13 |
| `retention/filesystem_retention_namespace.rs` | 78, 79, 85, 87, 165 list; **88, 167 kind of a listed entry**; 94 open directory; 123, 148 metadata of a name | A3, A6, A14 |
| `retention/filesystem_retention_snapshot.rs` | 69, 271 exact read; 152 admit profile; 156 clone; 157 fence; 160, 163, 166, 325, 326 open directories; 243, 334 metadata of a name | A1 to A6, A12, A13 |
| `retention/filesystem_retention_stage.rs` | 54 exclusive create; 55, 175 identity; 56, 57 write; 77 open; 91 sync; 107 link; 136 unlink; 141, 162 absence; 157 rename; 196 verify | A5, A7 to A10, A13, A15 |
| `retention/filesystem_retention_storage.rs` | 108, 141, 159, 179, 193, 211, 222, 250 directory sync; 107, 178, 210 stage sync; 118 create directory; 129, 273 open directories; 280 identity; 293 metadata of a name | A4, A5, A10, A11 |
| `retention/filesystem_retention_recovery.rs` | 241, 291, 306 stage sync; 242 create directory; 253, 324 open directories; 363 directory sync | A4, A10, A11 |
| `retention/filesystem_retention_recovery_observation.rs` | 63 open directory; 124 open; 129 metadata; 139 read; 153 verify | A5, A6, A13 |

## Limits

- **Btrfs behavior across a crash was not tested.** No row about Btrfs supports admitting it.
- **Keep did not run on admitted Btrfs.** It refuses the type number, so the Btrfs rows come from the operations Keep uses, not from Keep.
- **One kernel and one architecture.** Another kernel can answer differently. Upstream version boundaries were found by comparing release sources.
- **Several devices, redundancy profiles, compression, quotas and full disks** were not probed. The Btrfs profile above excludes only the first.
- **macOS was covered by reading the code only.** Its evidence is in [filesystem platform adapters](filesystem-platform-adapters.md).
- **The probes are not in the repository.** The commands in the next section repeat the observations that decide a conclusion.

## Repeat the key observations

Run these as root in a disposable Linux machine with e2fsprogs and btrfs-progs. They create images in the current directory and mount them on `/mnt`.

A writable ext4 that has a journal and does not use it. The first command after the mount prints `<none>`, and the second prints `has_journal`:

```sh
truncate -s 128M noload.img && mkfs.ext4 -q noload.img
mount -o loop,noload noload.img /mnt
cat "/sys/fs/ext4/$(basename "$(findmnt -no SOURCE /mnt)")/journal_task"
dumpe2fs -h noload.img 2>/dev/null | grep -o has_journal
umount /mnt
```

An ext2 with the extents flag on its root. `lsattr` prints an `e`:

```sh
truncate -s 128M ext2.img && mkfs.ext2 -q -O extents ext2.img
mount -t ext4 -o loop ext2.img /mnt && lsattr -d /mnt && umount /mnt
```

A read-only Btrfs snapshot on a writable mount. `findmnt` prints `rw`, and `touch` fails with "Read-only file system":

```sh
truncate -s 1G btrfs.img && mkfs.btrfs -q btrfs.img && mount -o loop btrfs.img /mnt
btrfs subvolume create /mnt/store && btrfs subvolume snapshot -r /mnt/store /mnt/frozen
findmnt -no OPTIONS /mnt; touch /mnt/frozen/file; umount /mnt
```

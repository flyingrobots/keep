# Filesystem platform adapters

Status: implemented. Production admits Linux ext4 and macOS APFS; the
[evidence record](../testing-evidence/filesystem-platform-adapters.md) states
what has been exercised and what has not.

This design adds native macOS storage while retaining Keep's exact-byte,
exclusive-writer, immutable-publication, and recovery contracts. It also defines
the boundary for admitting additional Linux filesystems without copying every
storage protocol. Windows and network filesystems are outside this work.

## The boundary

Keep has several storage **capabilities**, not four competing storage engines.
Initialization, catalog publication, retention publication, and recovery each
need a different subset of operations and a different authority state. Keep
those focused ports. Implement them over one admitted filesystem session.

```mermaid
flowchart TD
    C[Identity and transition laws] --> P[Semantic protocol ports]
    U[Common Unix filesystem protocol adapters] --> P
    U --> S[Pinned store authority and capability handles]
    S --> F[PlatformFilesystem mechanism boundary]
    L[Linux adapter and filesystem profiles] --> F
    M[Darwin adapter and APFS profiles] --> F
```

The diagram's arrows mean dependency or implementation, not execution order.
The protocol orchestrator calls its semantic port; the common Unix adapter
implements that port using the selected platform implementation.

The two boundaries have different purposes:

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Semantic protocol ports | Required effects, ordering obligations, typed outcomes | OS selection, descriptors, filesystem detection |
| Common filesystem adapters | Canonical namespace, pinned authority, exact verification, protocol effects | Linux or Darwin syscall policy |
| `PlatformFilesystem` | Root traversal; the profile and live coordinates of an opened directory | Catalog generations, retention policy, codecs, recovery decisions |
| Filesystem profile admission | Which observed configurations satisfy the supported contract | Caller-selected claims of safety, best-effort fallback |

The platform boundary is an internal infrastructure interface, not a domain
port pretending that POSIX descriptors are domain objects. Descriptor types
and capability-library types stay on the infrastructure side. Domain ports
continue to exchange semantic values. Existing codec-bearing protocol ports
are not a precedent for moving filesystem types into the domain.

## Why a factory is not the main abstraction

A factory can choose an implementation, but returning four unrelated objects
would let their locks, root handles, filesystem observations, or recovery state
diverge. It would also duplicate the operating-system work in four adapters.

Use one admitted root and retained writer authority as the construction root.
An initialization or reopen operation establishes that authority; subsequent
protocol adapters consume it or borrow it exclusively.

Keep's existing `FilesystemStoreAdmission` values
already establish much of this ownership discipline. Preserve those public
entry points during the implementation. A convenience `FilesystemStore` facade
is justified only if it removes repeated consumer orchestration; it must not
be required merely to select Linux versus macOS.

Backend selection occurs once through a native-platform alias. Adding a new
OS requires a platform implementation, its selection entry, and conformance
evidence. It must not require another catalog, retention, or
recovery state machine. Adding another filesystem on the same OS ordinarily
requires a profile and its evidence, not another implementation of every port.

## Platform interface

The implementation separates shared profile admission from native observations.
The `PlatformFilesystem` trait has two operations:

| Operation | Required result |
| --- | --- |
| Open a selected root (`open_root`) | Pinned readable directory, no symlink traversal |
| Admit a directory (`admit_directory`) | A supported writable local profile, or refusal; the directory's live device and mount coordinates |

The coordinates carry no object identity. Nothing persists them, and common code
compares them only within one operation.

These obligations hold on every platform but are not trait operations, because
one shared implementation serves both platforms:

| Obligation | Required result | Where it lives |
| --- | --- | --- |
| Observe an existing object | Exact descriptor-bound identity; no path reopening as a substitute | Common exact-record and lock code |
| Synchronize a regular file | All prior writes reach the platform's documented durable boundary, or an exact error | The standard library's `sync_all` on the retained handle |
| Synchronize a directory | Prior namespace effects reach that boundary, or an exact error | The same call on a directory handle |
| Acquire a native lock | Nonblocking kernel exclusion tied to the retained handle; typed contention | Common writer-lock and reader-fence code |
| Validate entry spelling | The actual namespace entry has the exact protocol spelling | The common directory wrapper; the check is compiled on macOS only |

Use concrete observation records, checked constructors, and typed refusals. No
`supports_durability: bool` supplied by a caller, no catch-all string capability
map, and no public boolean parameters.

Common code owns the protocol-directory list, checks every existing child,
and compares its device and mount with the root. Native implementations own
the evidence producers, not the decision to skip a required check. Required
but unreported properties are refusal, not a default value.

Do not add a trait for every POSIX operation. `cap-std` already provides shared
capability-relative file access, hard links, renames, and directory iteration.
Keep a common Unix implementation for those operations and introduce a native
hook only where semantics differ. No dynamic dispatch, per-operation heap
allocation, or reference-counted writer authority is needed for OS selection.

## Admission and continued authority

Platform admission covers the routes that admit a profile:
`FilesystemStoreAdmission::initialize` and `reopen`,
`FilesystemRetentionSnapshot::load` and the durable readers built on it, and
recovery admission and inventory. On those routes admission is ordered as
follows:

1. Pin the root through a no-follow traversal.
2. Observe its supported filesystem profile and every existing protocol child.
3. Refuse unrecognized names, wrong kinds, foreign mounts, and unsupported
   naming behavior before creating protocol artifacts.
4. Acquire root and writer-file exclusion, retaining the exact descriptors.
5. Revalidate the namespace and identities under writer authority.
6. Execute initialization, publication, or explicit recovery in existing order.
7. Return success only after all required synchronization succeeds.

Subsequent protocol admission must not revert to ambient path lookup. Newly
created children are verified through retained parent capabilities before use.
Existing substitution and uncertain-recovery refusals remain mandatory.

Three public routes admit no profile. `FilesystemCatalogSnapshot::load`,
`FilesystemCatalogSnapshot::load_for_verification`, and
`FilesystemWriterLock::try_acquire` open the selected path ambiently, so they
apply no filesystem-kind check and do not refuse a symbolic link in that path.
Every lookup beneath the opened root is still capability-relative, and the
exact-name check still applies to it. The repository-task entry points, compiled
only for tests and the `repository-tasks` feature, skip the profile by design.

An adapter's successful admission does not prove that the operator has not
shared a block device with another host, or that hardware honestly implements
flush commands. Local exclusive administration remains a deployment condition.
There is no claim of exclusion against arbitrary uncooperative mutation.

## Linux profiles

The first implementation preserves existing ext4 behavior: writable,
non-casefolded directories, no symlink traversal, and one device/mount across
the protocol namespace. `openat2` and `statx` remain native implementation
details. Missing required `STATX_MNT_ID` continues to refuse in production.

The ext family shares one superblock magic, so the profile also requires the ext4 features, read through the open directory ([ADR-0016](../adr/0016-ext4-feature-request.md)). On a kernel that does not know that request, two other observations stand in for it: the extents flag on the open directory, and a journal in use according to `/sys/fs/ext4`. The [platform contract](../formats/store/stage-recovery.md#platform-contract) states what each needs and refuses.

Do not promote every filesystem with a working `fsync` to supported status. The [filesystem assumptions record](../testing-evidence/filesystem-assumptions.md) lists what Keep assumes and which assumptions a running store can check.

| Candidate | Design treatment | Admission requirement |
| --- | --- | --- |
| ext4 | Preserve the profile, and refuse ext2, ext3 and ext4 without a journal in use | Existing laws plus adapter-equivalence regression evidence |
| XFS | First additional Linux candidate | Separate profile, real mounted-filesystem publication/recovery and sync evidence |
| Btrfs | Separate candidate | Subvolume identity, rename/link restrictions, and durability evidence |
| tmpfs | Test-only, not durable storage | Never admitted merely because synchronization returns success |
| OverlayFS | Not admitted by this change | Copy-up identity and backing-filesystem semantics require a distinct contract |
| NFS, SMB, FUSE, unknown types | Refuse | A future explicit contract and evidence, not a permissive fallback |

XFS and Btrfs consideration is part of this design; enabling them without
their evidence is not part of native macOS acceptance. The interface must
allow adding either without editing the protocol orchestrators.

## macOS profiles

The native target is local writable APFS, including the ordinary
case-insensitive variant and case-sensitive APFS. HFS+ and other filesystems
remain explicit future profiles. APFS snapshots and read-only mounts refuse
writer admission.

On the routes that admit a profile, root traversal uses descriptor-relative,
no-follow component opens. Handle
identity uses Darwin observations; it must not pretend that device identity
is independently observed mount identity. Symbolic links in the selected path
remain a refusal on those routes. The documentation must explain that `/tmp` on macOS is a
symlink and use the actual selected directory instead of silently resolving it.

Finder can write `.DS_Store` into a folder it displays. That entry refuses admission
until removed, so operators should not browse a store root in Finder.
Case-insensitive APFS needs an explicit naming contract. Keep-generated names
are canonical ASCII; their grammar must be injective under APFS name matching.
The actual names observed during namespace admission must match the grammar
byte-for-byte. `HEAD` must not be admitted through a foreign `head` entry,
and uppercase digest names must not silently alias canonical lowercase names.
The same obligation applies to reads, recovery, and publication reuse, not
only to store initialization. The adapter resolves a name, then requires it
byte-for-byte in a listing of the parent, on either naming variant. The listing
is the only observation of the stored spelling: `F_GETPATH` reports a name cached
on the vnode, which can belong to another hard link of the same file. Case
folding beyond ASCII and Unicode normalization need no special handling, because
the comparison is byte equality against whatever the lookup resolved.

Regular-file synchronization preserves the pinned Rust toolchain's full-flush
semantics. Rust 1.96's Apple `File::sync_all` calls `F_FULLFSYNC`. Directory
synchronization uses the same call on the directory descriptor; do not
catch `EINVAL` or `ENOTSUP` and return success, and do not silently substitute
plain `fsync` for a stronger promised operation.

The native adapter uses existing safe wrappers and needs no FFI: `fsid` only
repeats `st_dev` beside the filesystem type, so it is not read.

## Physical coordinates and durable compatibility

Content identities, canonical segment/catalog bytes, and storage profiles do
not depend on the OS. The platform work changed no bytes and no golden fixture.
[ADR-0010](../adr/0010-one-storage-format.md) did, on every platform alike: it
changed the format-definition digest and the `FORMAT` marker fixture and deleted
the migration fixtures. The segment, catalog, and publication-head bytes are
unchanged.

Physical coordinates are separate from logical content identity, and a store
persists none of them ([ADR-0010](../adr/0010-one-storage-format.md)). They exist
only within one operation, to keep every protocol directory on the root's device
and mount.

The Darwin mapping uses the checked 32-bit `st_dev` for both device and mount. A
negative `st_dev` refuses instead of being truncated. Darwin renumbers `st_dev` on
reattach, which cannot refuse a store because nothing records the old number.

A store has no OS-specific bytes, but moving one between operating systems has not
been exercised. Only same-OS copies have evidence.

## Failure model

The platform adapter cannot skip or combine named durability phases. An I/O
failure retains its source and protocol phase, and no success receipt is
created. Dropping an adapter releases resources; it does not commit or repair.

Publication retains the existing forward ordering and immutable artifacts.
Every interrupted prefix must reopen to the documented snapshot or explicit
recovery/refusal. Failure during recovery remains uncertain until re-observed.
Unknown filesystems, absent observation fields, wrong kinds, alias spellings,
foreign mounts, failed flushes, and contested locks all refuse.

The existing deterministic process-death harness is reusable, but a harness
that bypasses production platform admission cannot establish native support.
Native acceptance must enter through the ordinary public production path.
Process death is not a physical power-loss experiment.

## Implementation and acceptance

The work proceeds through independently working checkpoints, without enabling
an unfinished backend in production:

1. Extract native mechanism observation and shared admission policy while
   preserving Linux acceptance and every public signature.
2. Route OS-dependent durability and authority operations through that boundary.
3. Implement Darwin observations and exact namespace semantics, with typed
   refusal tests and a bounded native test environment.
4. Admit APFS only after production initialization, publication, reopen, reads,
   lock exclusion, corruption refusal, and recovery tests pass natively.
5. Run Linux regression validation, native debug/release checks, formatting,
   strict Clippy, dependency policy, and documentation checks. Add repeatable
   macOS CI coverage with explicit supported filesystem profiles.

An independently useful new adapter must pass the same semantic conformance
laws. Test both success and the boundary failures: symlinked roots/children,
case aliases, missing fields, read-only mounts, foreign devices/mounts,
replaced lock files, failed file/directory synchronization, and
each affected crash/recovery prefix. A quiescent copy of a complete root is not
a failure: since ADR-0010 it must open. Calibrate refusal assertions against
deliberately weakened evidence, separately from product execution results.

Build output is bounded within the aggregate 20 GiB Keep budget. Test stores,
scratch data, and logs share the separate 4 GiB budget, including a 128 MiB log
ceiling. Use one serialized reusable cache per incompatible OS toolchain;
native validation cannot reuse Linux object files. Every launch records actual
usage, free space, lock, enforced limits, timeout, and descendant cleanup.

## Sources and related contracts

- [Hexagonal boundaries](https://github.com/flyingrobots/keep/blob/3887f2a/docs/adr/0004-hexagonal-boundary-architecture.md).
- [Platform adapter decision](../adr/filesystem-platform-adapters.md).
- [Current filesystem contract](../formats/store/stage-recovery.md#platform-contract).
- [Filesystem contract at the design baseline](https://github.com/flyingrobots/keep/blob/3887f2a/docs/formats/segment-store-v1/recovery.md#platform-contract),
  on a page that has since been deleted.
- [Apple APFS naming variants](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html).
- [Apple file synchronization](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fsync.2.html).
- [Apple descriptor controls](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fcntl.2.html).
- [Linux ext4 format documentation](https://www.kernel.org/doc/html/latest/filesystems/ext4/index.html).

Apple's archived manual pages describe the syscall contract; actual APFS
support still requires native execution evidence on the recorded OS version.

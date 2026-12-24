# Preserve typed storage refusals

- Status: Accepted
- Date: 2026-10-26
- Owners: Keep filesystem, retention, and recovery adapters
- Related issue: [#110](https://github.com/flyingrobots/keep/issues/110)
  (roadmap T-01.2); salvaged from #133 on the closed #107 branch

## Context

T-01.2 requires every refusal to be typed by its boundary, to carry expected
and observed evidence where the boundary has it, and to preserve its source.
Several filesystem adapters on `main` still constructed `io::Error` values from
static strings or formatted messages, and two retention current-state checks
discarded their cause: a selected-namespace open failure became
`CommittedNamespaceUnavailable`, and a predecessor-root decode failure became
`PredecessorRootChanged`. A caller could distinguish those failures only by
parsing diagnostic text, and the original OS error or decoder refusal was
lost.

The storage ports return `io::Error`. That signature is an operational
contract, not a reason to erase the semantic payload.

## Decision

Every adapter-owned refusal is a typed `Error` value carried as the payload of
the `io::Error` its port returns. Callers recover it with `io::Error::get_ref`
and `downcast_ref`, then follow `Error::source`. Message text is presentation,
never a classification API.

Existing vocabularies are extended before new ones are created:

- `RetentionRecordRefusal` gains the publication-attempt and recovery-context
  state refusals, and reuses `KindOrLength` and `LengthOverflow` for a
  non-regular or unboundable retained stage.
- `RetentionCurrentStateRefusal` gains `CommittedNamespaceRead`, carrying the
  selected namespace and the original open failure, and
  `PredecessorRootRefused`, carrying the exact `RetentionRootDecodeError`.
  `PredecessorRootChanged` now means only a decoded selection mismatch.
  `CommittedNamespaceUnavailable` remains for compatibility but is no longer
  constructed.

New types own refusals that no existing vocabulary fits:

- `FilesystemOperationRefusal` for pinned-entry identity and kind,
  recovery-inventory bounds, and an empty protocol directory name;
- `FilesystemEntryIdentity` for device-and-inode evidence;
- `ReaderFenceRefusal` with the one admission law of the retention reader
  fence.

These adapters deliberately do not reuse `FilesystemNamespaceRefusal`:
verification classifies that payload as structural corruption, so reusing it
would reclassify failures that `main` reports as operational.

Every outer `io::ErrorKind` is unchanged from the textual error it replaces.
In particular, `CommittedNamespaceRead` remains `InvalidData`; the original
kind and OS code stay on its source.

## Alternatives considered

Keeping strings preserves familiar text but forces callers to parse messages.
A generic message wrapper is still a string refusal. Adding variants to the
exhaustive `WriterLockAcquireError`, `RecoveryInventoryError`, or
`FilesystemCatalogPublicationError` enums would break exhaustive matches in
external code; payloads carried in their existing `io::Error` sources do not.
Changing the I/O port signatures to protocol-specific error types would force
a breaking change on every storage port and implementation. Mapping a missing
namespace to `InvalidData` but other open failures to their operational kind,
as the #107 branch did, was rejected here because it would change how a
substituted namespace (`ENOTDIR`, `ELOOP`) is reported.

Source-text tests that scan production code for string constructors were
rejected as evidence (issue #168). They show what the source contains, not
what a caller can recover at runtime.

## Consequences

The public API gains four types and additive variants on two
`#[non_exhaustive]` enums. A caller that matched `PredecessorRootChanged` for
corrupt predecessor bytes must also handle `PredecessorRootRefused`.
Verification classification is unchanged: both new current-state variants are
classified like the variants they refine.

Identity, canonical bytes, publication order, synchronization, durability,
and recovery decisions do not change. Refusal evidence carries coordinates,
lengths, flags, and protocol names, never content bytes or physical paths.
Device and inode numbers are host-local diagnostics, not stable identity.

Runtime downcast laws cover each wired adapter except the empty protocol
name, which no caller can reach because every protocol name is a constant. On
the parent commit, which added the vocabulary but did not wire it, all 24
original laws failed at runtime. They cannot cover refusals reachable only
through overflow at the address-space limit.

## Amendment on 2026-12-04

This record was written before Keep moved to one storage format
(ADR-0010) and before the platform adapters. Landing it after them removed
four parts of the original decision, because their call sites no longer exist:

- `FilesystemMigrationRefusal`, with migration;
- the writer-authority variants, with the version-1 initialization storage;
- the crash-hook prefix variant, with the publisher prefix writers;
- the Linux ext4 profile variants. The platform adapters own that admission
  now. Their mount refusal is already typed as `FilesystemMountRefusal`, and
  their profile refusal is still a message.

The laws for those parts were removed with them.

## Addition on 2026-12-05

A second audit of `main` found these refusals still built from message
strings. Each now carries a typed payload under the rules above; every outer
`io::ErrorKind` is unchanged.

| Site | Kind | Payload |
| --- | --- | --- |
| A name opened for directory synchronization is not a directory | `NotADirectory` | `FilesystemOperationRefusal::SyncTargetNotDirectory`, with the observed kind |
| A protocol entry name is not one normal component | `InvalidInput` | `FilesystemOperationRefusal::EntryNameNotOneComponent` |
| A recovery stage ends before its admitted length | `UnexpectedEof` | `FilesystemOperationRefusal::RecoveryStageTruncated`, with both lengths |
| The store namespace entry count overflows | `Other` | `FilesystemOperationRefusal::NamespaceEntryCountOverflow` |
| A directory is outside the macOS APFS profile | `Unsupported` | `FilesystemProfileRefusal::{ApfsRequired, ReadOnlyMount, RemoteMount}` |
| A directory is outside the Linux ext4 profile | `Unsupported` | `FilesystemProfileRefusal::{Ext4Required, ReadOnlyMount, CaseFoldingDirectory, CoordinateUnobserved}` |
| A macOS root path has a prefix component | `Unsupported` | `FilesystemProfileRefusal::RootPrefix` |
| An observer allows more bytes than a write offers | `InvalidInput` | `SegmentStageObservationRefusal::WriteLimitExceedsInput`, with both counts |
| A stage reports more bytes than it was offered | `InvalidData` | `SegmentStageObservationRefusal::WriteExceedsLimit`, with both counts |

`FilesystemProfileRefusal` is a new public type. This replaces the statement
in the 2026-12-04 amendment that the platform profile refusal is still a
message. The platform adapters used to test all their requirements in one
condition and return one sentence. They now test them in a fixed order
(filesystem type, then writability, then locality on macOS or case
sensitivity on Linux) and report the first one unmet. The set of admitted
directories is the same. A refusal therefore proves one unmet requirement and
says nothing about the later ones. The ext4 magic is carried as `i128`
because the kernel's word type for it differs in width and sign across Linux
targets, and `i128` holds every one without a lossy conversion.

`SegmentStageObservationRefusal` is public only with the `repository-tasks`
feature, like the `ObservedSegmentStage` that returns it.

The recovery-stage `Display` text is unchanged. The other messages keep
their wording except the profile refusals, which now name the one unmet
requirement.

Runtime downcast laws cover each row except two. No caller can make the
namespace entry count overflow: the loop refuses with `UnexpectedEntry` as
soon as the count passes the number of canonical names. `RootPrefix` needs a
path prefix component, which no Unix path has. The profile laws exercise the
pure admission predicates (`admit_darwin_properties`,
`admit_linux_properties`, `require_coordinate_fields`) with stated inputs,
one law per requirement and one per ordering. Two macOS laws also use the
real `/dev` and `/System` mounts. No law uses a real remote APFS mount or a
real foreign, read-only or case-folding Linux mount.

### What remains

Issue #110 is now a container. Two tasks own the rest.

[#249](https://github.com/flyingrobots/keep/issues/249) owns payloads that a
caller outside the crate cannot name, and the last message:

- `FilesystemMountRefusal` (`src/adapters/filesystem_mount_refusal.rs`) is
  typed but private to the crate. It is the `Unsupported` payload when a
  protocol directory is on another device or mount.
- `EntrySpellingMismatch` (`src/adapters/filesystem_entry_spelling.rs`) is
  typed but private. It is the `InvalidData` payload of every exact-lookup
  refusal on macOS, where a name resolves to an entry spelled differently.
- `ExactRecordError` and its `ExactRecordRefusal`
  (`src/adapters/filesystem_exact_record.rs`) are typed but private.
  `ExactRecordError::into_io` makes them an `InvalidData` payload; store
  initialization (`store_initialization/initialization_entries.rs`) and the
  retention snapshot (`retention/filesystem_retention_snapshot.rs`) return
  that error.
- `ChunkVerificationError` (`src/authenticated_read/chunk_verification.rs`)
  is private and reaches one public seam. `ChunkReader::read` returns it as
  an `InvalidData` payload, and `TransferSource::stream_layout` hands that
  reader to the caller's consumer as `&mut dyn Read`. A consumer that reads
  therefore sees a payload it cannot name. The same refusal is always
  available typed: `stream_layout` returns it as
  `TransferSourceError::{ChunkMissing, ChunkHash, ChunkIdentityMismatch}`
  through `ChunkReader::transfer_refusal`, and `copy_layout` returns that
  `CopyError::Source` before it looks at the consumer's outcome. The
  reconstruction and range-read paths never wrap it in an `io::Error`; they
  map it to `ReconstructionError` and `RangeReadError`.
- `src/adapters/unsupported_filesystem.rs` still returns a message. It
  compiles only on platforms other than Linux and macOS, where no hosted job
  builds or tests it.

`TransferStop` (`src/pipeline/transfer.rs`) is private but is not in this
list, because no caller of the transfer functions receives it. The writer
returns it to the view's read core only after recording the failure, and
`run` reports a recorded failure as `TransferError::{Sink, Cancelled,
Accounting}` before it looks at what the read core returned. Only a
`ContentReads` implementation sees it, as the error of its own write.

[#248](https://github.com/flyingrobots/keep/issues/248) owns the one
misclassification: `observe_linked` in
`src/adapters/store_initialization/initialization_observation.rs` maps every
`verify_named` failure, including an I/O failure, to
`StoreInitializationRefusal::MarkerLinkMismatch` and drops the cause.

## Addition on 2026-12-05: nameable payloads

A typed payload that a caller cannot name is evidence the caller cannot
recover: `downcast_ref` needs the type. Issue
[#249](https://github.com/flyingrobots/keep/issues/249) owned the payloads
that were typed but private to the crate. Each is now a public type. This
section replaces the #249 list under "What remains" above.

| Payload | Kind | Reached through | Change |
| --- | --- | --- | --- |
| `FilesystemMountRefusal` | `Unsupported` | Platform admission of a store whose protocol directory is on another device or mount | Exported |
| `EntrySpellingMismatch` | `InvalidData` | Any macOS exact lookup that resolves a differently spelled entry | Exported on every platform; its field is private behind `expected()` |
| `ExactRecordRefusal` | `InvalidData` | Store initialization's marker stage; `FilesystemRetentionSnapshot::retained_root` | Exported; the payload is now the refusal itself |
| `ChunkVerificationError` | `InvalidData` | The reader a `TransferSource::stream_layout` consumer receives | Exported |
| `TransferStop` | `Other` | The writer a transfer hands to a `ContentReads` implementation | Exported; moved to `src/pipeline/transfer_stop.rs` |

Every outer `io::ErrorKind` and every `Display` text is unchanged. The enums
are `#[non_exhaustive]` and documented. No payload carries content bytes or a
path.

These are evidence types, not capabilities. An outside caller can construct
the four enums, as it can the existing `FilesystemProfileRefusal` and
`FilesystemNamespaceRefusal`: `#[non_exhaustive]` on an enum does not prevent
that. Keep never accepts one from a caller as proof of anything, and a
value's existence proves nothing about a store.

Four decisions were made along the way.

`ExactRecordError` stays private, and `ExactRecordError::into_io` now carries
`ExactRecordRefusal` itself. The wrapper's other variant, `Io`, is never a
payload: `into_io` returns that `io::Error` unwrapped. Exporting the wrapper
would have published a variant no caller can receive. The payload's `Debug`
text therefore loses its `Refused(..)` wrapper. Verification's corruption
classifier downcasts the refusal and classifies exactly as before.

`ChunkVerificationError` is exported instead of being replaced by the public
`TransferSourceError`, which carries the same coordinates. An `io::Error`
payload must be `Send + Sync`, and `TransferSourceError::View` boxes an error
that is not.

`TransferStop` is exported although no caller of the transfer functions
receives it, which the section above gave as the reason to leave it out.
`ContentReads` is public and unsealed, so an implementation outside the crate
is a public boundary too: it emits into the transfer's writer and needs to
tell the transfer's stop from a failure of its own.

`EntrySpellingMismatch` carries the entry name the lookup asked for. That is
exactly one path component, a protocol name within its directory, never a
path and never the differently spelled name the directory holds. The type is
defined on every platform so portable code can name it; only the macOS
lookup constructs it. The numbers in `FilesystemMountRefusal` are host-local
diagnostics, like those of `FilesystemEntryIdentity`: Darwin renumbers a
device each time a volume mounts.

### Laws

`tests/refusal_payload` holds one public law per payload. Each provokes the
refusal through a public entry point, downcasts the payload, and asserts its
exact evidence:

- `FilesystemMountRefusal::Device`: `FilesystemStoreAdmission::reopen` of a
  store with a second APFS volume attached over `staging`, with both device
  numbers checked against `stat`. macOS only.
- `EntrySpellingMismatch`: `FilesystemStoreAdmission::reopen` after `FORMAT`
  is renamed `format`. macOS only; on a case-sensitive volume the law
  requires `FilesystemNamespaceRefusal::MissingFormatMarker` instead.
- `ExactRecordRefusal::KindOrLength`: `retained_root` with a directory under
  the selected root's name. `ExactRecordRefusal::KindLengthOrIdentity`:
  initialization with `FORMAT.next` replaced by a byte-equal copy, through
  the `repository-tasks` phase observer.
- `ChunkVerificationError::Missing`: `stream_layout` over a durable snapshot
  whose catalog holds a layout and none of its chunks, with the typed
  `TransferSourceError::ChunkMissing` required to agree.
- `TransferStop::{Sink, AlreadyStopped, Cancelled}`: `transfer_blob` over a
  `ContentReads` implementation defined in the test.

These parts of the exported types have no public law:

- `FilesystemMountRefusal::Mount`, and the Linux producer of either variant.
  Linux needs root to mount a second ext4 filesystem, and macOS reports the
  device number for both coordinates, so `Device` always refuses first there.
  The in-crate laws over `admit_child_identity` cover both variants.
- `ChunkVerificationError::{Hash, IdentityMismatch}` through `stream_layout`.
  The in-crate reader law covers `IdentityMismatch`. No law provokes `Hash`
  through the reader; it has no law at any level.
- The other four `ExactRecordRefusal` variants. They leave through the same
  `into_io` conversion. The in-crate exact-record laws cover `Bytes` and
  `RemainedVisible`. `TrailingBytes` needs a record that grows between its
  length check and its read, and `LengthOverflow` cannot occur where `usize`
  is no wider than `u64`; neither has a law at any level.
- `TransferStop::Accounting`, which needs a count past `u64::MAX`.

### What remains after #249

No typed payload that crosses a public API is private. Every type in `src`
that implements `Error` is exported from the crate root with all features
enabled, except `ExactRecordError`, which no longer leaves the crate.

One message remains. `src/adapters/unsupported_filesystem.rs` returns
`Unsupported` with a sentence, and it stays that way for these reasons:

- It compiles only on platforms other than Linux and macOS. No hosted job
  builds one, and the crate does not build for `wasm32-wasip1` on the pinned
  toolchain because a dependency needs an unstable feature there. A change
  to this file would ship without ever having been compiled.
- No existing `FilesystemProfileRefusal` variant says that the platform has
  no admitted profile. Typing the refusal means a new public variant whose
  only producer is that uncompiled file.
- The message is the only refusal such a platform returns from root opening
  and directory admission, so `Unsupported` already classifies it and there
  is no second case for a caller to tell apart by text.

Type it when a job builds a platform without a production adapter.

[#248](https://github.com/flyingrobots/keep/issues/248) fixed the
`observe_linked` classification. The function now lives in
`src/adapters/store_initialization/initialization_marker_link.rs` and
reports a failed observation as `StoreInitializationError::Io` at
`ObservePrefix` with the filesystem's error as its source. This supersedes
the last paragraph of "What remains" above, which describes the
misclassification.

## Addition on 2026-12-24

The Linux profile checks one more requirement after the three above, for [issue #478](https://github.com/flyingrobots/keep/issues/478): the filesystem is ext4 and not ext2 or ext3. The outer kind stays `Unsupported`. This narrows the set of admitted directories.

| Site | Payload |
| --- | --- |
| The directory has no extents flag | `FilesystemProfileRefusal::Ext4ExtentsNotObserved`, with the inode flags |
| The mounted filesystem uses no journal | `FilesystemProfileRefusal::Ext4JournalNotInUse` |
| `/sys` lacks or withholds the journal state, or the device has no certain name | `FilesystemProfileRefusal::Ext4JournalUnobserved`, with the device numbers, the failed step as `Ext4JournalObservation`, and the operating system's error number if there was one |

Initialization reports the first row also for a protocol directory that it created, before its commit point, as `StoreInitializationError::Platform`.

Any other error of that observation, such as `EMFILE`, `ENOMEM` or `EIO`, says nothing about the filesystem and is returned unchanged.

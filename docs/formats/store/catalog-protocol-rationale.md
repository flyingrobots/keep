# Catalog-Protocol Rationale

This note records the format-local choices behind the segment, catalog, and
publication-head protocol, first specified as `keep.segment-store/v1` and
unchanged in the [Keep store format](README.md). ADR-0005 owns the cross-cutting decision to bind
format, publication, crash states, and recovery into one protocol.

## Three artifacts instead of one mutable file

Segments own immutable record bytes. Catalog generations own the current map
from logical identity to physical evidence. The publication head owns the
single mutable choice of current generation.

Keeping those concerns separate makes the smallest mutable durable artifact
128 bytes. Readers can verify and retain one immutable catalog while a writer
constructs the next generation. Later compaction can move physical records by
publishing a new catalog without changing logical identity or rewriting old
segments in place.

## Fixed widths and big-endian integers

Every field has one offset and one width. Positional records make duplicate
fields unrepresentable, avoid serializer defaults, and permit bounds to be
checked before allocation. Big-endian fixed-width integers match Keep's
existing identity and flat-layout protocols and give byte ordering the same
direction as numeric ordering where a field is compared lexically.

## Typed records inside bounded segments

One file per chunk would turn the directory into an implicit catalog and
require one durable directory entry for every chunk. One monolithic log would
leave all historic evidence coupled to one mutable tail. Bounded immutable
segments amortize synchronization while preserving finite verification,
recovery, retirement, and compaction units.

Version 1 admits only chunk and flat-layout records because those are the two
logical storage records already specified and implemented. The record header
has no generic extension payload. An unknown kind or nonzero flag is
mandatory-to-understand and refused.

The 60-byte identity slot fits the existing canonical binary `LayoutId`.
Chunk records use the first 36 bytes for their checked length and digest and
require the remaining bytes to be zero. A fixed slot keeps every record
header the same size without making chunk and layout identities
interchangeable.

## Record checksums and sealed-segment digests

Each record checksum localizes corruption and binds the typed identity header
to the exact payload. A segment digest binds the complete header, every
record and record checksum, and the nonrecursive prefix of the seal. The seal
checksum then protects the complete seal including that digest.

The digest is a physical coordinate, not logical content identity. Two
segments may lawfully store the same logical records in different record
orders and therefore have different segment digests. Catalog entries retain
logical identity separately.

The seal includes redundant lengths and counts so a decoder can compare
declared, calculated, and actual framing before trusting offsets. Redundancy is
checked evidence, not permission to select whichever value looks plausible.

Complete-segment admission also refuses a repeated logical identity inside one
segment. Even byte-identical duplicates would create multiple physical
locations for one catalog key and make later location selection needlessly
ambiguous. The reader records one identity coordinate per policy-admitted
record, sorts that temporary bounded index only to detect duplicates, and
retains the segment's physical record order for iteration.

Seal admission is deliberately phased for readers. Fixed seal coordinates and
the seal checksum are established before its count bounds the record walk.
Every record checksum and logical identity is then admitted before the
physical segment digest. The admitted segment is published to the caller only
after all phases succeed, while ordinary record corruption still reports the
more local record boundary instead of collapsing into a digest-only refusal.

## Canonical catalog ordering

Catalog entries sort by record kind and then by the exact meaningful identity
bytes. Chunk and layout identities remain different types even if their
digests happen to match. Duplicate logical keys are refused rather than
resolved by "last write wins."

The catalog includes record offsets, lengths, payload lengths, and record
checksums. Those values let a reader reject an entry that does not name one
complete record before it materializes a payload. The enclosing segment
digest separately binds the immutable file. Admission first scans the complete
segment grammar and records its top-level spans, so record-shaped bytes inside
a payload cannot become a second physical record merely because a catalog
points at them.

Catalog generations form a checked predecessor chain. Generation 1 uses an
all-zero predecessor digest; every later generation increments by exactly one
and embeds the previous catalog digest. This does not create application
history or retention authority. It only prevents a writer from publishing
over a stale physical generation without noticing.

## Fixed-name staging

One writer permits one fixed segment stage, one fixed catalog stage, and one
fixed next-head file. Fixed names avoid clocks, random numbers, process IDs,
and collision retry policy in the durable protocol. Recovery must classify or
explicitly dispose of an existing stage before another transaction begins.

The immutable pool names include verified digests. Naming is an adapter
detail, but its canonical lowercase grammar makes recovery deterministic and
prevents multiple spellings of one physical artifact.

That grammar requires case-sensitive, byte-preserving directory names.
Case-folding or normalization aliases would let a noncanonical spelling reach
canonical bytes before recovery could refuse the path, so version 1 rejects
such filesystems instead of weakening path identity.

## Flush, sync, link, unlink, rename, and directory sync

`flush` moves language or library buffers toward the operating system. File
synchronization asks the platform to make file bytes and required metadata
durable. Rename changes directory entries atomically. Directory
synchronization makes that namespace change durable. None substitutes for
another.

Every immutable artifact is synchronized before it is hard-linked into its
pool. Every writable staging handle is closed first, and complete verification
uses a new read-only handle. Hard-link creation is atomic and no-clobber: it
cannot overwrite an existing digest-derived name. Because path resolution can
race the pre-link read, the resolved pool entry is reopened and completely
verified after both new-link and existing-name outcomes. Only after that check
is the pool directory synchronized; the staging link is then removed, and the
staging directory is synchronized after that removal. A crash between link and
unlink leaves two names for the same verified immutable bytes, which recovery
can classify without guessing.

The publication head is the only replaced protocol file. It is replaced only
after every referenced immutable artifact is durable. Success is returned
only after the root-directory sync following head replacement.

## Persistent advisory lock

The writer lock file persists and its contents carry no authority. Writer
ownership requires successful exclusive kernel locks on both the pinned store
root inode and the exact `writer.lock` inode. The root lock prevents a second
cooperative Keep process from acquiring a replacement lock-file inode while
the first writer remains live. Process death releases both locks without
requiring presence-based stale-file cleanup.

This deliberately excludes uncooperative processes, multi-host operation, and
filesystems whose advisory locks do not provide the required exclusion.
Weakening either lock would violate one-writer publication rather than improve
availability.

## Platform admission before publication

The writer lock proves process-scoped exclusion; it does not prove
case-sensitive names, single-host ownership, hard-link and replacement
semantics, or directory durability. The writer therefore consumes an opaque
admission value, now `FilesystemStoreAdmission`, that owns the acquired
lock. The proof is bound to that exact root authority and cannot be
constructed from metadata or caller assertion.

The production proof producer admits one deliberately narrow profile: Linux,
writable ext4, a store-root inode without ext4 casefolding, no symbolic link in
the selected path, and successful file and directory synchronization calls.
Initialization then refuses any root that is not an initialization prefix
before mutation, acquires and retains `writer.lock`, and returns the proof only
after its commit point; the version-1 initializer that created just the three
catalog-protocol directories is retired
([Initialization](initialization.md)).

The profile treats local single-host mounting as an environmental precondition,
not as a fact derivable from `statfs`. A shared or multiply mounted ext4 volume
is outside the admitted operating contract even if its filesystem magic
matches. Keep can prove the selected kernel and filesystem mechanisms; it
cannot prove that an administrator has not exposed the block device to another
host or that acknowledged synchronization survives dishonest hardware.

Rejected alternatives were treating `FilesystemWriterLock` as sufficient,
accepting a caller-selected boolean or platform enum, and approving any
filesystem whose individual operations returned success. Each would let an
unsupported platform manufacture the authority that the proof is meant to
represent.

## Repository-task publisher admission

The repository-tasks feature must preserve the platform-admission invariant for public catalog publisher authority (#150). Its legacy locked-root constructor performs actual production profile checks before creating an admission proof; a retained lock and lenient identity probe are insufficient. Keeping the existing method signature avoids an unnecessary source compatibility break, while its documentation explicitly corrects the former bypass behavior. The crash harness uses ordinary production initialization for its publisher so that unsupported scratch platforms fail honestly. A separate unchecked public publisher or a caller-provided admission flag would recreate the defect. Other repository adapters have separate admission boundaries and are not certified by this catalog-specific change.

## Sealed-stage observation

Repository segment observation keeps writable stage authority private (#146). The former sealed `map_stage` callback could mutate an already synchronized stage while keeping the original receipt metadata; publication-time revalidation did not make that receipt truthful. `ObservedSegmentStage` now owns the stage and performs its actual write, flush and synchronization operations, exposing only lengths and before/after durability events to its observer. Its specialized sealed `without_observer` conversion drops the observer and preserves the same hidden stage and metadata together. There is no arbitrary user conversion of a sealed stage. Returning an error from an after-write hook cannot undo bytes; an `Interrupted` cause is retained inside a non-retryable I/O error so ordinary write retry cannot duplicate those effects. A new arbitrary unwrap trait or caller-supplied closure would reopen the capability escape and was rejected.

## Observation before recovery

Store opening performs no repair. It produces either one verified reader
snapshot, a typed recovery inventory and plan, or a refusal. This separation
prevents a read-only process from mutating evidence and lets tests inject
crashes into recovery itself.

Reusable staging, valid orphan, truncated tail, corrupt seal, stale
generation, and ambiguity remain distinct because they authorize different
future actions. In particular, a valid orphan is preserved but invisible; it
is not silently promoted or deleted.

Explicit discard fingerprints are computed only after the canonical stage
name selects its format maximum and a limit-plus-one stream proves the complete
observed bytes fit. Oversized evidence is preserved and refused before hashing
rather than turned into unbounded recovery work.

## Recovery synchronization failures

A failed parent-directory synchronization cannot undo a successful unlink or rename. Stage discard and next-head finalization therefore preserve the removal/finalization outcome in the synchronization error, alongside the original typed I/O cause and stage or target. This also distinguishes an effect performed in the current invocation from an already-absent or already-current retry. Omitting the outcome forces callers to guess which path ran; labeling every synchronization failure as a new mutation falsely attributes an earlier invocation's work to a retry.

The error provides no durability receipt and makes no claim that an earlier removal or replacement capability could not fail after effects. No wire format, publication order, writer-authority rule or re-observation requirement changes. Adding the outcome field changes exhaustive source patterns over the affected public error variants; callers may bind it or use `..`.

Stage completion follows the same rule (#213): `SynchronizePool` carries the link-or-admission outcome returned by the link capability earlier in the same invocation (pool verification runs between it and the pool sync), and `SynchronizeStaging` carries the removal-or-absence outcome returned by the removal capability immediately before the staging sync. Errors returned by an effectful capability itself (stage removal, link or admission, head replacement) are worded as a stopped step with unconfirmed effects, never as a refusal or as an effect that did not happen, because a capability can fail after it has acted. A current-head observation is described as observed, not durable. Whether a receipt from a retry after a genuine directory-sync failure proves durability is an open question in #214.

## Deferred capabilities

Version 1 does not define retention roots, deletion, garbage collection,
compaction, encryption, compression, multiple writers, network filesystems,
Windows durability, background scheduling, or application namespaces.
Adding any of those requires evidence that preserves this protocol's exact
identity, visibility, and refusal laws.

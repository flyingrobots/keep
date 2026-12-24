# Direct Initialization

This page owns how a `keep.segment-store/v2` store comes into existence. It
adds no byte format: `FORMAT` keeps the grammar in
[Format marker](recovery.md#format-marker), and every other record keeps the
grammar of its own page. [ADR-0010](../../adr/0010-one-storage-format.md)
records the decision that initialization replaces migration as the only entry
into the store format.

## Committed namespace

An initialized store root holds exactly:

```text
writer.lock
reader.lock
FORMAT
staging/
segments/
catalogs/
retention/roots/
retention/manifests/
gc/
recovery/dispositions/
```

Catalog `HEAD` is absent until the first catalog is published. Each directory
is empty, and `writer.lock` and `reader.lock` are zero-length regular files.
Nothing in the store records the root directory's device, inode, mount, or
path, so a quiescent copy of a committed store opens and holds the same
content, and it is a second, independent store; see
[Portable stores](recovery.md#portable-stores).

A committed store with no catalog `HEAD` is a defined state, not an inferred
one. Writer reopen admits it. The first catalog publication proves the
absence instead of assuming it: it refuses unless `segments` and `catalogs`
are empty, and the retained-closure gate refuses unless `retention/roots` and
`retention/manifests` are empty, as
[catalog publication](catalog-publication.md#forward-protocol) specifies. A
reader refuses it with `FilesystemRetentionSnapshotError::Unpublished` after
admission and the reader fence.

## Forward protocol

`FilesystemStoreAdmission::initialize` runs under exclusive writer
authority. It performs these phases in order:

| Phase | Operation | Durable effect |
| --- | --- | --- |
| `AdmitPlatform` | open the root no-follow and admit the platform profile | none |
| `ObservePrefix` | classify the root without mutation | none |
| `OpenAndLockWriterFile` | create or open `writer.lock`, lock it, synchronize it and the root | `writer.lock` |
| `DiscardIncompleteMarkerStage` | only on resume: remove an incomplete `FORMAT.next`, synchronize the root | stage removed |
| `WriteMarkerStage` | exclusively create `FORMAT.next` and write the 96 canonical bytes | stage bytes |
| `SynchronizeMarkerStage` | synchronize `FORMAT.next` and reverify its bytes and identity | durable stage |
| `SynchronizeRootAfterMarkerStage` | synchronize the root | durable stage name |
| `AdmitReaderFence` | create zero-length `reader.lock`, synchronize the root | `reader.lock` |
| `AdmitDirectory` | create each directory below in order, synchronize its parent | one directory |
| `AdmitCreatedDirectories` | require the platform profile of the root and of every protocol directory | none |
| `LinkMarker` | hard-link `FORMAT.next` to `FORMAT` without replacement | `FORMAT` |
| `SynchronizeRootAfterMarker` | synchronize the root | **commit point** |
| `RemoveMarkerStage` | remove `FORMAT.next` | stage removed |
| `SynchronizeRootAfterCleanup` | synchronize the root | durable cleanup |

The directory order is `staging`, `segments`, `catalogs`, `retention`,
`retention/roots`, `retention/manifests`, `gc`, `recovery`, and
`recovery/dispositions`. A directory that already exists is admitted only if it
is a real directory that holds nothing but the canonical children already
created before it. Every creation is followed by a synchronization of its
parent, so each name is durable before the next one is created.

`AdmitPlatform` runs before these directories exist, and a new directory can lack what its parent shows: on ext4 with `inline_data` the root can have the extents flag and a new directory not. `AdmitCreatedDirectories` therefore checks each of them, by the rule that every reopen applies, before the marker is linked. A resume from the marker-linked state checks them before `SynchronizeRootAfterMarker`. A refusal is `StoreInitializationError::Platform` with the typed profile refusal as its source. It leaves the [directory prefix](#states-and-results) with all nine directories, or the marker-linked state where the call found that. Neither is a store: `FORMAT.next` is present, every route refuses the root, and it holds no content of this call. A later `initialize` refuses it in the same way as long as the directories are outside the profile, and it changes nothing. Keep removes neither. A refused directory prefix is safe to remove; look into a marker-linked root first, because it [can hold a populated store](#states-and-results).

`AdmitCreatedDirectories` is a check and not a `StoreInitializationPhase`, because it has no effect that process death could interrupt.

Initialization never writes `FORMAT` in place. `FORMAT.next` is written
before any directory exists and made durable first.
It is the evidence that this root is a Keep initialization in progress. A root
of directories without it is never adopted.

### Commit point

The commit point is the root synchronization that follows `LinkMarker`.
Before it, the store does not admit. Neither the existence of `FORMAT` nor the
presence of the protocol directories proves completion: `FORMAT` is linked
while `FORMAT.next` still names the same inode, and every admission refuses a
root that holds `FORMAT.next`. `FORMAT.next` is removed only after the commit
synchronization returned, so a root holding `FORMAT` without `FORMAT.next` can
be observed only after the commit is durable. Initialization returns writer
authority only after `SynchronizeRootAfterCleanup`.

What the laws witness is the order of requests, not durability. The lock
phase and the three root-synchronization phases call one synchronizer, which
`initialization_commit_tests` substitutes:

- `the_commit_synchronization_runs_after_the_link_and_before_stage_removal`
  requires the commit synchronization to be requested after `LinkMarker`
  returned and before `RemoveMarkerStage` begins, while both `FORMAT` and
  `FORMAT.next` exist; and
- `a_failed_commit_synchronization_leaves_an_unadmitted_resumable_store` fails
  that request and requires `StoreInitializationError::Io` at
  `SynchronizeRootAfterMarker`, no later phase, an admission refusal as
  `InitializationIncomplete`, and a retry that resumes from the marker-linked
  state.

The reader fence, each directory admission, and the discard of an incomplete
stage synchronize their parent directly. No law observes those calls.

That the production synchronizer makes the root durable is established by
reading it, not by a test. A synchronizer changed to do nothing passed the
complete native test suite when tried against `fb355d66`. The process-death
matrix was not run against it and is not expected to expose it either, because
the page cache survives process death. No power-loss test exists. The
[mutation record](../../testing-evidence/single-format-mutants.md) holds both
runs.

## States and results

Initialization classifies the root before it creates `writer.lock`, and again
after it holds the lock. Only the locked classification authorizes effects;
the first exists so that a refused directory is never mutated, not even by
creating `writer.lock`. Every state has exactly one result for each entry
point:

| State | Root holds | `initialize` | writer and reader admission |
| --- | --- | --- | --- |
| empty | nothing | create from the start | refuse: no `writer.lock` |
| locked | `writer.lock` | resume at `WriteMarkerStage` | refuse `MissingFormatMarker` |
| incomplete marker stage | + a strict canonical prefix of `FORMAT.next` | discard it, then write it | refuse `InitializationIncomplete` |
| marker staged | + canonical `FORMAT.next` | resume at `SynchronizeMarkerStage` | refuse `InitializationIncomplete` |
| reader fence | + `reader.lock` | resume at `SynchronizeMarkerStage` | refuse `InitializationIncomplete` |
| directory prefix *k* | + the first *k* directories | resume at `SynchronizeMarkerStage` | refuse `InitializationIncomplete` |
| marker linked | + `FORMAT` naming the inode of `FORMAT.next` | resume at `SynchronizeRootAfterMarker` | refuse `InitializationIncomplete` |
| committed | `FORMAT` without `FORMAT.next` | refuse `AlreadyInitialized` | admit |
| anything else | | refuse, no mutation | refuse |

Every state that holds the canonical `FORMAT.next` and no `FORMAT` resumes at
`SynchronizeMarkerStage` and replays the later phases. Each replayed phase is
idempotent: the stage is reopened and verified by its exact bytes and inode,
an existing `reader.lock` or directory is admitted by kind, length, and
membership and its parent is synchronized again, and the link never replaces
an entry. Replay therefore never depends on knowing which synchronization
completed before process death. A synchronization failure returns
`StoreInitializationError::Io` at that phase and leaves the state on the
table, so a retry resumes and repeats the synchronization.

Refusals carry their evidence as `StoreInitializationRefusal`:

- an entry outside the initialization namespace, a directory or `reader.lock`
  without `FORMAT.next`, a directory out of order, or an entry inside a
  protocol directory other than its canonical children is `NotAPrefix`,
  naming the entry by its path;
- a canonical entry of the wrong kind, such as a link where a directory
  belongs, is `WrongKind`, with expected and observed kinds;
- a `FORMAT.next` whose bytes are not a prefix of the canonical marker, or
  that is longer than 96 bytes, is `MarkerStageMismatch`, with expected and
  observed lengths;
- a `FORMAT` beside `FORMAT.next` that is not the same inode with the same
  canonical bytes is `MarkerLinkMismatch`, reported only when a name was
  observed to disagree: it is not a regular file, or it was opened and its
  inode, length, or bytes differ;
- a `writer.lock` or `reader.lock` that is not zero-length is
  `NonEmptyLockFile`, with its observed length; and
- `FORMAT` without `FORMAT.next` is `AlreadyInitialized`.

A classification that the filesystem failed is not a refusal. It proves
neither that the root is a prefix nor that it is not, so it returns
`StoreInitializationError::Io` at `ObservePrefix` with the filesystem's error
as its source.

Marker-link verification applies the rule to `FORMAT.next` and to `FORMAT`,
each in two observations. It first reads the entry's kind without following
it, before any open of that name. An entry that is not a regular file, such as
a symbolic link or a directory at either name, is a demonstrated fact about
the namespace and is `MarkerLinkMismatch`. It then opens and reads the entry.
A failed kind observation, open, metadata read, or read is indeterminate and
is the I/O failure, as is an open that fails because the entry changed after
its kind was observed. Nothing is retried. A name that vanishes between the
root listing and its verification is also the I/O failure, with `NotFound`:
the listing no longer holds, and what replaced it was not observed.

Resume from the marker-linked prefix reopens `FORMAT.next` and verifies both
names again under the same rule, because the root can change after the locked
classification: the reopen of `FORMAT.next` is itself preceded by its kind
observation. A demonstrated disagreement at either name found there is
`MarkerLinkMismatch`, and a verification the filesystem failed is the I/O
failure at `ObservePrefix` with its source. Either returns before
`SynchronizeRootAfterMarker` and mutates nothing.

Resume from the marker-staged, reader-fence, and directory prefixes reopens
`FORMAT.next` alone under the rule of its classification, for the same
reason. It reads the kind without following the name, then opens and reads
the stage through that one handle. A stage that is not a regular file is
`WrongKind`, and one that is not exactly the 96 canonical bytes, a canonical
prefix that became shorter included, is `MarkerStageMismatch` with expected
and observed lengths. A failed kind observation, open, metadata read, or read
is the I/O failure at `ObservePrefix` with its source, as is a stage that
vanished, with `NotFound`. Either returns before `SynchronizeMarkerStage` and
mutates nothing. The stage is then bound to the inode that open returned.

The failure is returned before any later phase runs. At the first
classification the root is untouched. At the second, nothing follows the lock
phase. A retry classifies the root again. `initialization_marker_link_tests`
holds the laws for both outcomes at classification, and
`initialization_resume_link_tests` and `initialization_resume_stage_tests`
hold them at resume. The resume laws enter
resume through a test-only seam with the classified prefix, because no public
entry point exposes the window between the locked classification and resume:
nothing runs there that an observer could use to change the root. The
permission laws cannot run as root and fail there.

The marker-linked state admits a populated committed namespace, not only an
empty one. Process death cannot produce one, because admission refuses
`FORMAT.next`. A filesystem that loses the stage removal at power failure
could, after later writes made other entries durable. Removing a second name
for the committed marker's inode loses nothing, so initialization completes the
cleanup instead of refusing a committed store forever.

### Retention absence

The initialization prefixes require `retention/roots` and
`retention/manifests` to be empty and `retention` to hold nothing else. Missing
retention state therefore never means "nothing is retained" when an artifact
contradicts it: a stray root, manifest, head, or stage refuses as
`NotAPrefix`. After commit, retention publication and the
retained-closure gate own that law.

### Concurrent attempts

Writer authority is the root directory lock and then the `writer.lock` lock,
both nonblocking. Of two concurrent attempts, one acquires them. The other
refuses with `WriterLock { source: Busy }`, or, if it acquires them after the
first committed, with `AlreadyInitialized`. Both classifications run under the
lock, so the second attempt never resumes the first one's phases.

### Roots of the retired version 1

Version-1 admission and initialization are deleted
([#198](https://github.com/flyingrobots/keep/issues/198)). A former version-1
root (`writer.lock`, `staging`, `segments`, `catalogs`, and `HEAD`) is not an
initialization prefix, so `initialize` refuses it unchanged and every open
path refuses it as `MissingFormatMarker`. A root holding only an empty
`writer.lock` is the `Locked` prefix of this protocol and resumes.

## Process-death matrix

`cargo xtask durability-crash-matrix --sequence initialization`
runs the production initializer in a subprocess and kills it before, during,
and after each boundary. The parent then checks the exact inventory and bytes,
the admission refusal or result, and runs `initialize` again as recovery. It
then requires writer reopen, publishes a first catalog through the
writer, and reads the blob back.

| ID | Boundary | During |
| --- | --- | --- |
| `KEEP-CRASH-081` | `OpenAndLockWriterFile` | after the lock |
| `KEEP-CRASH-082` | `WriteMarkerStage` | a 48-byte strict prefix |
| `KEEP-CRASH-083` | `SynchronizeMarkerStage` | before |
| `KEEP-CRASH-084` | `SynchronizeRootAfterMarkerStage` | before |
| `KEEP-CRASH-085` | `AdmitReaderFence` | after |
| `KEEP-CRASH-086` | `AdmitDirectory` | after each of the nine directories |
| `KEEP-CRASH-087` | `LinkMarker` | after |
| `KEEP-CRASH-088` | `SynchronizeRootAfterMarker` (commit point) | before |
| `KEEP-CRASH-089` | `RemoveMarkerStage` | after |
| `KEEP-CRASH-090` | `SynchronizeRootAfterCleanup` | before |
| `KEEP-CRASH-091` | `DiscardIncompleteMarkerStage`, inside recovery | after |

The matrix has 41 cases. It is process-death evidence. It does not claim
power-loss behavior, which depends on the filesystem honoring each
synchronization.

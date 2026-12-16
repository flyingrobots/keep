# Which adapter laws can be stated backend-neutrally

Status: investigation for
[#271](https://github.com/flyingrobots/keep/issues/271), dated 2026-12-05.
Every `path:line` below is at commit
`99f8084eda4512cf0bcab6a95faffc339dd5cfe2` on `main`. This page maps what
exists. It writes no law, designs no port and orders no work. The read laws
are [#270](https://github.com/flyingrobots/keep/issues/270), the staging laws
are [#272](https://github.com/flyingrobots/keep/issues/272), and the first
read-law revision is [#311](https://github.com/flyingrobots/keep/issues/311).

What is pinned and what is current: the counts, the line numbers and the
statements about what exists are pinned to `99f8084e`. The reference store was
moved from `src/reference/` to `src/adapters/reference/` by
[#306](https://github.com/flyingrobots/keep/pull/306) (#289), after that
commit. Paths below name the current location; file names did not change, and
the line numbers were not re-checked against the moved files. The
`src/store/port_laws.rs` citations name a file that exists at the pin and is
removed by the read-law publication in
[#307](https://github.com/flyingrobots/keep/pull/307).

## Answer

No area of the six is fully neutral today. Each verdict is in the table.

| Area | Verdict | Port or public boundary |
| --- | --- | --- |
| Canonical identity equivalence | Could exist with the present ports, for everything except receipt contents | `ContentReads::reconstruct_layout`, `ContentStaging::stage` |
| Staging semantics | Could exist with the present ports, with one implementation until [#82](https://github.com/flyingrobots/keep/issues/82) | `ContentStaging`, `StagedContent`, `CommitReceipt` |
| Refusal consistency | Could exist for the two refusal classes the oracle already names (past the end, absent); the rest waits on an undecided question | The `Error + 'static` associated types, plus a per-backend oracle |
| Corruption of stored bytes | Needs a new port capability | None: no port can alter stored bytes |
| Corruption through a supplied record | Public inherent route on each adapter, outside the port | None: the port takes identities, not records |
| Interruption recovery | Two meanings. Caller I/O interruption could exist now. Process death is adapter-specific | None for process death |
| Retention semantics | Durable-specific with today's ports, assessed through its own contract; a port that named retention would change that | None: the ports have no retention concept |

- **The reference store can never exercise three of the six**: interruption
  recovery after process death, retention, and durability. Its module states
  that "no API makes a retention, crash-recovery, or durability claim"
  (module docs of `reference`, `src/adapters/reference/mod.rs:3-5`). It can exercise
  identity, staging and read refusals. Corrupt stored bytes reach it only
  through crate-private fields in its own unit tests. A corrupt or unbacked
  record reaches it through a public inherent method, not through the port
  ([Corruption detection](#corruption-detection)).
- **The durable adapter can never exercise staging**: no durable type
  implements `ContentStaging` (`src/store/mod.rs:10`; implementors are listed
  [below](#staging-semantics)).
- **Two area words carry more than one meaning**, and the issue's question
  about them is therefore open: "interruption" (process death, or a short or
  interrupted `Read`/`Write` of the caller) and "staging" (the logical
  `ContentStaging`, or the filesystem `staging/` directory the durable writer
  uses).
- **Ten findings** are in [Findings and their cards](#findings-and-their-cards);
  seven have a filed task and the other three have an existing card or need none.
- **"Certified" is defined** in [What "certified" means](#what-certified-means)
  and asserts only that a named suite version passed at a named commit.

## Method and limits

The inventory is `#[test]` functions found by one awk program over tracked
Rust files. It finds 1710 at this commit, in 453 files.

```bash
git ls-files 'src/**.rs' 'tests/**.rs' 'xtask/**.rs' 'src/*.rs' 'tests/*.rs' | sort -u |
  xargs awk 'FNR==1{p=0} /^[[:space:]]*#\[test\]/{p=1;next}
    p&&/^[[:space:]]*(#\[|\/\/)/{next}
    p&&/fn [A-Za-z_0-9]+/{match($0,/fn [A-Za-z_0-9]+/);
      print FILENAME":"FNR":"substr($0,RSTART+3,RLENGTH-3); p=0; next} p{p=0}'
```

Counts below filter that list with `grep -E` on the file path, and the
predicate is named beside each count. A predicate is a path match, not a
reading of each test. Counts without a named test list are therefore
upper bounds on the laws in that area, and only the tests named in the
tables were read.

## Fact, inference, question

Each area below separates three kinds of statement. **Facts** cite the source.
**Inferences** are this investigation's reading of the facts. **Questions**
are open.

A neutral law, in this page, is a statement whose preconditions and
observables are all expressible through `ContentReads`, `ContentStaging`,
`StagedContent` and `CommitReceipt` plus a per-backend oracle that recognises
refusals. The existing read laws are the model: `reconstructs_exactly`,
`ranges_exactly` and `absence_refuses`
(`src/store/port_laws.rs:27`, `:46`, `:77`) take a populated view and a
`RefusalOracle` (`src/store/port_laws.rs:18`).

## Facts that hold across every area

- The read port has five methods (`src/store/reads.rs:38`, `:45`, `:56`,
  `:68`, `:80`). Its receipts are bounded only by `Copy + Debug + Eq`
  (`src/store/reads.rs:21`, `:23`), and its errors only by `Error + 'static`
  (`src/store/reads.rs:25-29`). A neutral law cannot read an identity, a view
  coordinate or a range from a read receipt, and cannot classify a refusal
  without an oracle.
- The write port is `ContentStaging::stage` and `stage_expected`, each taking
  `&'store mut self` (`src/store/staging.rs:59`, `:71`), and
  `StagedContent::commit(self)` (`src/store/staging.rs:41`). `CommitReceipt`
  does expose `target()` and `layout_id()` (`src/store/staging.rs:13`).
- `ReferenceStore` implements `ContentReads` and `ContentStaging`
  (`src/adapters/reference/port.rs:30`, `:76`). `DurableSnapshot` implements
  `ContentReads` (`src/adapters/durable/port.rs:14`). `DurableStore` does not.
  One more type implements `ContentReads`: `TwoWrites` in
  `tests/refusal_payload/transfer_stop_laws.rs:42`, whose header calls the
  trait "public, unsealed" and written outside the crate. It is a
  deliberately non-conforming view that writes two slices, so a wrong outside
  adapter already exists. The search is
  `git grep -n 'impl.*ContentReads\|impl.*ContentStaging' -- src tests xtask`.
- The published read laws were not on `main` at the pinned commit:
  [#307](https://github.com/flyingrobots/keep/pull/307) (open when this page
  was revised) carries `tests/read_law_conformance/` with 18 deliberately wrong
  adapters. This page did not read it. Such an adapter shows that a suite
  notices wrong bytes. It does not show that an adapter detects corruption of
  its own stored bytes, which needs the adapter to hold bytes that something
  alters.
- The generic read laws are `#[cfg(test)] pub(crate)`
  (`src/store/mod.rs:23-24`), so at the pinned commit no code outside the crate
  can call them. #307, which has not merged to `main`, publishes them.
- Both adapters run the three read laws once each:
  `reference_backend_satisfies_the_read_laws_through_the_port`
  (`src/adapters/reference/port_law_tests.rs:38`) and
  `a_durable_snapshot_satisfies_the_generic_read_laws_through_the_port`
  (`src/adapters/retention/durable_port_law_tests.rs:33`). The reference run
  uses 192 KiB of content and three ranges. The durable run uses the one byte
  `[0]` and the ranges `(0, 1)`, `(0, 0)` and `(1, 0)`.
- A durable view is not populated through any port. The durable tests build a
  store through `tests/support/populated_store.rs` (12 functions, mentioned by 27
  files) and the retention fixtures. [#82](https://github.com/flyingrobots/keep/issues/82)
  is the card for a durable `ContentStaging`.

## Canonical identity equivalence

### Facts about identity

- The oracle is independent of both adapters:
  `conformance/layout/v1/layouts.tsv` freezes four cases (`empty`,
  `one-zero`, `max-plus-one-zeros`, `zeros-long`), built with `b3sum` before a
  production encoder existed
  ([corpus origin](../../../conformance/layout/v1/ORIGIN.md)). The Worldline
  corpus freezes six blob identities
  (`conformance/golden-file-worldline/v1/identities.tsv`).
- Reference, through the port: 4 tests in
  `tests/adapter_layout_identity/staging_laws.rs`, one per frozen case, all
  calling `require_frozen_identity<S: ContentStaging>` (`:48`) and
  `publish<S: ContentStaging>` (`:31`). Each asserts the staged and the
  committed `layout_id` equal the frozen one.
- Durable, through the port: 4 tests in
  `tests/adapter_layout_identity/durable_laws.rs`, one per frozen case. The
  read goes through `serve<R: ContentReads>` (`:53`). The assertions that
  compare the receipt (`:75`, `receipt.receipt().layout_id()`) and that
  recognise the refusal of an identity one digit away (`:89`, matching
  `DurableReadError::LayoutMissing`) name `DurableSnapshot` and its error.
- One test binds both files to the corpus:
  `every_frozen_layout_case_has_its_adapter_laws`
  (`tests/adapter_layout_identity/case_coverage_law.rs:17`). The header of
  `tests/adapter_layout_identity.rs` says "no adapter is compared with
  another" and "Delete when a published adapter conformance suite (#272)
  subsumes these laws".
- Blob identity, Worldline corpus: `public_reference_store_executes_the_golden_worldline`
  (`tests/golden_file_worldline/storage_assertions.rs:19`) runs the 10-step
  scenario through the reference store's inherent API. The durable store runs
  the same six identities in
  `reopened_durable_views_reconstruct_every_worldline_identity`
  (`tests/golden_file_worldline/durable_assertions.rs:15`). No single function
  runs a case through both adapters.
- `tests/golden_file_worldline/suite.rs` holds 10 tests on blob identity, the
  text and binary coordinates and the harness itself; none names an adapter.

### Inferences about identity

- A neutral law exists with the present ports for both halves of the frozen
  layout cases: stage and commit under the frozen identity
  (`ContentStaging`, already generic) and serve the frozen identity and
  refuse its neighbour (`ContentReads`, already generic in `serve`).
- The observable for the staging half: `StagedContent::layout_id()` equals
  `CommitReceipt::layout_id()` equals the frozen value. For the read half:
  `reconstruct_layout(frozen)` emits exactly the regenerated source, and
  `reconstruct_layout(one digit away)` refuses with nothing written.
- The receipt comparison at `durable_laws.rs:75` cannot be stated neutrally
  because the read receipts expose no identity. That is a fact about
  `src/store/reads.rs:21`, not a defect of the test.
- [#272](https://github.com/flyingrobots/keep/issues/272) names the staging
  half. The read half is [#342](https://github.com/flyingrobots/keep/issues/342).

### Questions about identity

- Should "equivalence" compare the adapters with each other, or hold each to
  the corpus? The existing laws do the second. Only the second needs no
  second backend.

## Interruption recovery

### Facts: caller-side interruption

- Reference: `committed_blob_reconstructs_exactly_through_short_writes`
  (`tests/streaming_cas/reconstruction_laws.rs:14`),
  `range_reads_complete_short_and_interrupted_writes` (`tests/range_read.rs:72`),
  `short_and_interrupted_reads_preserve_blob_and_layout_identity`
  (`tests/streaming_cas/ingestion_laws.rs:113`),
  `source_failures_preserve_io_boundaries_and_broken_read_counts`
  (`:131`) and
  `source_failure_releases_staged_payload_and_preserves_committed_content`
  (`tests/streaming_cas_memory.rs:193`).
- Durable: 6 tests in `tests/golden_file_worldline/durable_output_laws.rs`
  (including `durable_reconstruction_completes_short_and_interrupted_writes`,
  `:18`) and 4 in `durable_writer_failures.rs`. Both cover the output
  writer. None covers a failing staging source, because there is no durable
  staging.

### Facts: process death

- The reference store has no law and no state that survives a process. The
  contract says so (module docs of `reference`, `src/adapters/reference/mod.rs:3-5`;
  `ReferenceStore` type docs, `src/adapters/reference/store.rs:12-15`).
- Durable evidence is the crash matrix, `cargo xtask durability-crash-matrix`.
  It has 7 sequences (`xtask/src/durability_crash_point.rs:26`), 62 crash
  points (`:193`), three positions per point
  (`xtask/src/durability_crash_position.rs:16`), and 41 cases in the
  initialization sequence alone
  (`xtask/tests/durability_crash_case_contract.rs:109`). I did not run it
  and did not total its cases.
- Its restart check reads the filesystem: the path inventory, bytes, hard-link
  identity and the `FORMAT` marker (`xtask/src/durability_crash_matrix/restart.rs`),
  then recovery classification (`restart/semantic.rs`). Two sequences end by
  reconstructing a blob through `DurableStore::reconstruct`
  (`restart/initialization.rs:278-290`, `restart/retained_catalog.rs:223`).
  The others read through `FilesystemCatalogSnapshot`.
- Path-matched counts. Tests under `src` and `tests` with `recovery` in the
  path: 283 in 82 files (upper bound). With `store_initialization` in the path: 24 in
  4 files (upper bound). Crash and recovery tests under `xtask` (`durability_crash` or
  `retention_recovery` in the path): 20 in 8 files (upper bound), plus 7 in
  `xtask/tests/segment_store_protocol_contract/recovery_laws.rs`.
- Twelve storage traits shape the recovery and publication protocol
  (`SegmentStage`, `SegmentStageObserver`, `CatalogPublicationStorage`,
  `RetainedCatalogPublicationStorage`, `RecoveryInventoryStorage`,
  `RecoverySegmentResumeStorage`, `RecoveryStageCompletionStorage`,
  `RecoveryStageDiscardStorage`, `RecoveryNextHeadFinalizationStorage`,
  `RetentionPublicationStorage`, `RetentionRecoveryStorage`,
  `RetentionViewSource`). All twelve are re-exported at the crate root
  (`src/lib.rs`) and each has an implementation that is not the filesystem,
  in tests (for example `tests/recovery_stage_discard/storage_double.rs:63`,
  `tests/retained_catalog_publication/model_storage.rs:86`). Their methods
  are protocol steps (`link_root`, `replace_head`, `synchronize_parent`),
  so a double records or scripts the order of steps.
- Open crash cards: [#119](https://github.com/flyingrobots/keep/issues/119),
  [#123](https://github.com/flyingrobots/keep/issues/123),
  [#221](https://github.com/flyingrobots/keep/issues/221).

### Inferences about interruption

- Caller-side interruption has neutral laws now. Observable: for any
  populated view, a writer that returns short counts or `ErrorKind::Interrupted`
  still receives the exact bytes, and a writer that fails reports the
  accepted prefix. The writer-failure half needs an oracle that recognises
  "write failed".
- Process death is durability-specific: no in-memory equivalent exists, so
  the ruling's idea 4 note applies and the crash matrix is its own contract.
- The only observable a neutral recovery law could assert is
  `contains_blob` and `reconstruct` after reopening: the readable set equals
  the set before the interrupted operation or the set after it, and every
  readable blob reconstructs exactly. Stating it needs two operations no port
  has: interrupt a write at a boundary, and reopen the store. The matrix does
  both by killing a child process group, which is a filesystem technique.
- The twelve storage traits are ports of the filesystem protocol's executors.
  A law over them would hold an executor to a step order, not a store to a
  content contract. Their doubles show that such laws already run without a
  filesystem, but they certify the executors, not an adapter.

### Questions about interruption

- Does the ruling's "interruption recovery" mean process death or caller I/O
  interruption? The page treats both.
- Is a recovery law over the twelve storage traits part of adapter
  certification, or a separate protocol-conformance suite?

## Corruption detection

### Facts about corruption

Two different things are called corruption, and the evidence splits along
that line.

- The verification policy is shared and crate-private: `ChunkSource`
  (`src/authenticated_read/chunk_verification.rs`, `pub(crate)`), implemented
  for both stores (`impl ChunkSource for ReferenceStore`,
  `src/adapters/reference/chunk_source.rs:6`; `impl ChunkSource for CatalogChunks`,
  `src/adapters/durable/snapshot.rs:66`).

Corruption of stored bytes:

- Reference tests inject faults through crate-private fields, `store.chunks`
  and `store.blob_layouts` (compiled only under `cfg(test)`):
  `corrupted_stored_chunk_refuses_before_output`
  (`src/adapters/reference/reconstruction_tests.rs:9`),
  `a_corrupt_selected_chunk_refuses_before_output`
  (`src/adapters/reference/range_read_tests.rs:62`), and the four state-corruption
  laws in `src/adapters/reference/staged_blob_tests.rs` (`:18`, `:103` and two others)
  that require a committed state with a missing chunk or a missing index to
  refuse repair. That is 6 tests.
- Durable tests inject faults by rewriting a segment file:
  `a_corrupt_selected_chunk_preserves_exact_record_refusal_before_output`
  (`tests/golden_file_worldline/durable_corruption_laws.rs:18`) and
  `a_corrupt_selected_chunk_refuses_a_range_before_output` (`:70`). That is
  2 tests.
- The same fault is refused differently. A flipped payload byte is
  `ReconstructionError::ChunkIdentityMismatch` at read time on the
  reference store (`src/adapters/reference/reconstruction_tests.rs`, asserted after
  the read). On the durable store the same flip is
  `SegmentRecordDecodeError::ChecksumMismatch`, raised when the snapshot is
  pinned (`durable_corruption_laws.rs:57-64`). A durable chunk-identity
  mismatch is reached only by segment admission tests
  (`tests/segment/identity_laws.rs:98`,
  `tests/segment_record/admission_laws.rs:40`), none through a store read.
- Durable admission does not require every chunk: a snapshot over a layout
  whose other chunks are absent serves a range inside the present chunk
  and refuses whole reconstruction as `ChunkMissing`
  (`durable_range_properties.rs:150`).
- What reading the source establishes about pinning: the restart loader
  loops over every segment digest the catalog names and calls
  `AdmittedSegment::decode` on each
  (`src/adapters/catalog_restart_segments.rs:58`, `:96`). The decoder
  validates the identity index by walking every record in the segment
  (`src/adapters/segment_reader.rs:60`, `src/adapters/segment_identity_index.rs:34-42`),
  and each record is decoded with its checksum and then admitted
  (`admit_record`, `src/adapters/segment_record_cursor_decode.rs:90-107`).
  Admission is `ChecksummedSegmentRecord::admit`
  (`src/adapters/checksummed_segment_record.rs:47-52`), which calls
  `segment_record_admission::admit` (`src/adapters/segment_record_admission.rs:11-24`).
  For a chunk record that calls `admit_chunk` (`:44-50`), which hashes the
  payload and refuses with `ChunkIdentityMismatch` when the hash differs from
  the record's identity. Established by reading, not by running: a pin refuses
  a corrupt chunk in any segment the catalog names, whether or not a read
  selects it. The checksum catches a raw flip, and the identity check catches
  a record whose checksum was rewritten to match.

A supplied corrupt record:

- Each adapter has a public inherent route that takes a layout or record the
  caller supplies, outside the port. Reference:
  `ReferenceStore::reconstruct_admitted_layout(&AdmittedLayout, ..)`
  (`src/adapters/reference/reconstruction.rs:83`), used from outside the crate by
  `whole_blob_mismatch_refuses_before_writing_any_bytes`
  (`tests/streaming_cas/reconstruction_laws.rs:35`, a wrong target) and
  `missing_chunk_refuses_before_writing_any_bytes` (`:71`, a layout no chunk
  backs). Durable: `reconstruct_admitted_layout`, `reconstruct_record`,
  `read_admitted_layout_range` and `read_record_range`
  (`src/adapters/durable/layout_reads.rs:25`, `:57`, `:84`, `:112`), used by
  `supplied_corrupt_whole_record_reports_input_decode_before_output`
  (`tests/golden_file_worldline/durable_layout_laws.rs:136`) and
  `supplied_corrupt_range_record_reports_input_decode_before_output` (`:171`).
  That is 2 tests on each adapter.
- The `ContentReads` methods take identities and ranges, never a layout or a
  record (`src/store/reads.rs:38-80`).

What a deliberately wrong outside adapter shows:

- `TwoWrites` (`tests/refusal_payload/transfer_stop_laws.rs:42`) is such an
  adapter for transfer, and #307 pends 18 for the read laws (see
  [Facts that hold across every area](#facts-that-hold-across-every-area)).

**Durable-format corruption evidence**, by path predicate (each an upper
bound): `tests/segment*` 77 in 25 files; `tests/catalog*` plus
`src/adapters/catalog_*` 100 in 34; `tests/layout*` 16 in 6; verification
(`tests/verification*`, `tests/blob_verification*`, `verification` under
`src/adapters/retention`) 37 in 13. There are 13 fuzz targets
(`git grep -c 'fuzz_target!' -- fuzz`), including `segment_format`,
`catalog_format` and `retention_format`.

### Inferences about corruption

- Stored bytes. A neutral law has an observable: after one stored chunk is
  altered, a read that covers it writes nothing and refuses. It needs a way
  to alter the stored bytes of one chunk, and the ports have none. The two
  existing injectors cannot be generalised: one is private field access, the
  other is a file layout. The "needs a new port capability" verdict applies
  to this half.
- A deliberately wrong adapter that serves altered bytes tests that a suite
  notices wrong bytes. It does not test that an adapter detects corruption
  of its own stored bytes, because the adapter never held the true bytes.
- A supplied record. A neutral statement would need a way to hand a record
  or layout to a view through the port, and an oracle that recognises the
  refusals (`BlobIdentityMismatch`, a missing chunk, an input decode
  failure). Neither exists; the routes are inherent methods with different
  shapes (an `AdmittedLayout` on the reference store, encoded bytes plus a
  decoder on the durable one). Whether to add one is a question, not a gap
  this page decides; it is [#348](https://github.com/flyingrobots/keep/issues/348),
  "Decide whether refusing a supplied corrupt record is a conformance law".
- The detection stage differs by adapter, so "refuses before output" is
  shared and "refuses at the moment of the read" is not.
- Corruption of the durable bytes (checksums, framing, headers, catalogs)
  has no in-memory equivalent and belongs to the durable format contracts.

### Questions about corruption

- Does the durable store detect a corrupted chunk that a range read does not
  select? The reference store does not, by design
  (`an_interior_range_loads_only_its_single_overlapping_chunk`,
  `src/adapters/reference/range_read_tests.rs:12`). By the reading cited
  above, yes: the pin refuses it, and since #343 this is observed. The laws in
  `tests/golden_file_worldline/durable_unselected_corruption_laws.rs` corrupt a
  chunk that no read selects, first or later in the segment, and show the pin
  refusing with the record's coordinates, by checksum for a raw flip and by
  chunk identity under a recomputed checksum; a read of the intact blob refuses
  the same way and writes no byte ([#343](https://github.com/flyingrobots/keep/issues/343)).
- How does a neutral law inject a fault into a backend it knows nothing about?
  Candidates are outside this investigation's scope; the fact is that none is
  present.

## Staging semantics

### Facts about staging

- Implementors of `ContentStaging`: one, `ReferenceStore`
  (`src/adapters/reference/port.rs:76`).
- Reference tests that touch the port or its laws: 4 in
  `tests/content_store_port.rs`, 1 refusal law in
  `src/adapters/reference/port_law_tests.rs:61`, 4 frozen-identity laws in
  `tests/adapter_layout_identity/staging_laws.rs`. Of these, the three
  limit and identity refusals at `tests/content_store_port.rs` name
  `IngestionError` and `LayoutValidationError` directly. Only `round_trip`
  (`:34`) is generic.
- Reference-only tests on its inherent API: 10 in
  `tests/streaming_cas/ingestion_laws.rs`, 7 in
  `tests/streaming_cas_memory.rs`, 3 in
  `tests/streaming_cas/reconstruction_laws.rs`, 5 in
  `tests/streaming_cas/refusal_laws.rs`, 1 in
  `tests/streaming_cas/model_laws.rs`, 1 in `src/adapters/reference/chunk_staging.rs`.
  Several are reference-specific by name: capacity refusals,
  deduplication, allocation counts.
- `staged_content_is_invisible_until_explicit_commit`
  (`tests/streaming_cas/ingestion_laws.rs:28`) calls the inherent
  `stage(&mut reader, LayoutEntryLimit::MAXIMUM)` and reads the store while
  the staged value is alive. Through the port, `stage` borrows the store
  mutably for the staged value's life (`src/store/staging.rs:59`), so no
  read view can coexist with a staging. The port-level invisibility law
  is observable only after the staging is dropped:
  `the_byte_limit_refuses_at_the_read_that_would_cross_it`
  (`src/adapters/reference/port_law_tests.rs:61`) does that.
- Durable "staging" is a different thing: the `staging/` directory of the
  filesystem store, segment stages and catalog stages. Path-matched counts (each an upper bound):
  `tests/catalog_writer` 16, `tests/catalog_filesystem_publication` 14,
  `tests/catalog_publication` 9, `tests/segment_writer` 11,
  `tests/retained_catalog_publication` 25, and 19 across
  `tests/segment_filesystem_stage*`, `tests/observed_segment_stage*`,
  `src/adapters/filesystem_segment_stage_tests.rs` and
  `src/adapters/filesystem_catalog_publisher_tests.rs`.
- The durable fixtures publish with `populated_store::create` and then run
  `populated_store::retain` (`tests/adapter_layout_identity/durable_laws.rs:31-37`)
  before a blob is readable by its identity. See
  [Retention semantics](#retention-semantics).

### Inferences about staging

- Neutral staging laws exist with the present ports for: the receipt
  carries the identities the staging reported; a limit refusal leaves
  nothing readable; `stage_expected` with a wrong identity refuses and
  names both; a dropped staging leaves nothing readable. Observables are
  `StagedContent::target`, `layout_id`, `CommitReceipt::target`, `layout_id`,
  and `contains_blob` after the staging ends.
- "Invisible until commit" is not observable through the port on one store.
  That follows from the signature alone.
- Capacity, deduplication and allocation laws are adapter-specific.
- Until #82, a staging law has one implementation, so a pass proves nothing
  about a second backend.

### Questions about staging

- Is the durable `staging/` directory in scope for "staging semantics"? The
  ruling's list reads as the logical port.

## Retention semantics

### Facts about retention

- Neither port mentions retention. `ContentReads` says only that a durable
  view "can fail to answer even a membership question"
  (`src/store/reads.rs:16-18`).
- Reference: no retention concept. `contains_blob` documents "Presence is not
  retention or durability" (`ReferenceStore::contains_blob`, `src/adapters/reference/store.rs:72`). The one test that
  names retention asserts the absence of a claim:
  `identical_chunks_are_deduplicated_without_a_retention_claim`
  (`tests/streaming_cas/ingestion_laws.rs:48`).
- Durable: a blob is served only if a retained root anchors it.
  `unretained_blob_refuses_without_output_but_exact_catalog_layout_remains_readable`
  (`src/adapters/retention/durable_read_law_tests.rs:117`) shows
  `contains_blob` false and `reconstruct` refusing `DurableReadError::BlobMissing`
  for a published but unretained blob, while `reconstruct_layout` of its
  layout succeeds. The refusal's message is "no retained root anchors the blob"
  (`src/adapters/durable/error.rs:113`), while the reference store's
  `ReconstructionError::BlobMissing` means no committed layout names the blob.
- Other durable laws seen through the read port:
  `an_unsatisfied_retained_closure_refuses_snapshot_admission_before_output`
  (`tests/golden_file_worldline/durable_closure_refusal.rs:29`),
  `a_pinned_read_keeps_its_retained_view_after_release_publication` (`:38`)
  and `durable_snapshot_holds_the_collector_fence_until_drop` (`:101`) in
  `src/adapters/retention/durable_view_law_tests.rs`, and 2 process tests in
  `tests/reader_fence_process.rs`.
- Retention evidence by path predicate (`retention` or `retained` in the path
  under `src` and `tests`): 360 tests in 122 files (upper bound), of which 99 in 34 also
  match `recovery`. Garbage collection has 10 tests in 4 files (upper bound); the names
  in `tests/gc_retirement_*` all concern encoding, decoding and refusal of
  the intent and receipt codecs.
- A retention law has `cargo xtask durability-crash-matrix` evidence for the
  `retention` and `retained-catalog` sequences. The requirement
  `KEEP-RETENTION-015` is recorded as in progress
  (`docs/formats/store/requirements.md:25`).

### Inferences about retention

- Retention publication, closure, reader fencing and collection are
  durable-specific with today's ports and are assessed through their own
  contract. A port that named retention would change that verdict.
- One neutral statement is adjacent: which blobs a view claims to hold. The
  same method, `contains_blob`, is true for a reference blob after commit
  and false for a durable blob that is published but unretained. A staging
  law of the form "after commit, `contains_blob` is true" would hold for the
  reference store and fail for a durable writer that does not also retain.
- No collection law can exist yet: none of the 10 garbage-collection test
  names concerns collection.

### Questions about retention

- What does `ContentStaging::commit` promise to a reader, and does a durable
  implementation have to include retention to keep that promise?
- Is `BlobMissing` one class across adapters, given that the two variants
  carry different meanings?

## Refusal consistency

### Facts about refusal

- The oracle is two function pointers, `past_end` and `absent`
  (`src/store/port_laws.rs:18-22`). The reference oracle is at
  `src/adapters/reference/port_law_tests.rs:15-23` and the durable one at
  `src/adapters/retention/durable_port_law_tests.rs:24-31`.
- The shapes differ. Past the end: `RangeReadError::RangePlan(OutOfBounds)`
  on the reference store; the same value wrapped in
  `DurableReadError::RangeRead(Box<..>)` on the durable store
  (`src/adapters/durable/error.rs:103-105`). Absent blob:
  `ReconstructionError::BlobMissing` against `DurableReadError::BlobMissing`,
  two variants of two enums with the same name. Absent layout: the same
  pair for `LayoutMissing`.
- Durable adds variants with no reference analogue: `DurableReadError::Retention`
  and `::View`, and `DurableStoreError::Locator`, `::RootMissing`,
  `::RootDecode` and `::Closure` (`src/adapters/durable/error.rs`).
- Staging refusals are `IngestionError::ByteLimitExceeded`,
  `IngestionError::Layout(EntryLimitExceeded)` and
  `IngestionError::BlobIdentityMismatch`, asserted by name
  (`tests/content_store_port.rs`). No staging oracle exists.
- Refusal tests by adapter, from the files read: reference, 5 in
  `tests/streaming_cas/refusal_laws.rs`, 1 in
  `src/adapters/reference/range_read_tests.rs` (`:37`), 3 in
  `tests/content_store_port.rs`, 9 in all; durable, 5 in
  `durable_refusal_laws.rs`, 4 in `durable_layout_laws.rs`, 2 in
  `durable_namespace_laws.rs`, 1 in `durable_closure_refusal.rs`, and 8 in
  `tests/refusal_payload/`, 20 in all. The two supplied-record tests on each adapter that an earlier reading counted here are now under [corruption detection](#corruption-detection).
- Three cards plan a refusal vocabulary. #270 keeps `RefusalOracle`;
  [#272](https://github.com/flyingrobots/keep/issues/272) adds a staging
  oracle "in the pattern of `RefusalOracle`";
  [#273](https://github.com/flyingrobots/keep/issues/273) plans "a per-backend
  classification into a shared vocabulary".

### Inferences about refusal

- Equal typed variants across adapters cannot be required: durable has
  variants the reference store can never produce, and the two `BlobMissing`
  variants are different types.
- Equal classes can be required for the classes both adapters reach: absent
  blob, absent layout, range out of bounds, chunk missing. Range out of bounds
  and chunk missing are one shared inner type, `RangeReadError` or
  `ReconstructionError`, wrapped by durable. Absent blob and absent layout are
  two outer variants, so the shared vocabulary is partial today.
- Three plans for a vocabulary have no single owner.

### Questions about refusal

- Does "refusal consistency" mean equal classes or equal typed variants? The
  facts favour classes for what both adapters reach, which is the
  inference above, not a decision.
- Where does a class that only one adapter reaches live?

## What the reference store can never exercise

| Area | Reference store | Durable snapshot |
| --- | --- | --- |
| Identity equivalence | Exercised (staging) | Exercised (reads) |
| Staging semantics | Exercised | Never: no durable writer implements the port |
| Refusal consistency | Exercised for read classes and staging | Exercised for read classes; no staging |
| Corruption of stored bytes | Only through crate-private fields in unit tests | Only through file rewrites |
| Corruption through a supplied record | Public inherent route, outside the port | Public inherent route, outside the port |
| Interruption (caller I/O) | Exercised | Exercised for the output writer |
| Interruption (process death) | Never | Own contract |
| Retention | Never | Own contract |
| Durability, namespace and platform admission | Never | Own contract |

"First certified implementation" for the reference store therefore covers,
once published: the read laws (#270), the staging laws (#272), frozen
identity, and the read-refusal classes. It covers no retention, no recovery
after process death, no durable corruption, and no area for which no neutral
law exists today.

## What "certified" means

In this repository, an adapter is **certified** when this statement holds:

> Adapter *A*, at commit *C*, passed every law of conformance-suite version
> *V*, on platform *P*, on date *D*.

The issue's wording names a suite version, a date and a commit. The platform
is an addition of this page, for the owner to confirm: the durable adapter
admits only some platforms, so a pass without one is ambiguous.

It asserts:

- the suite version and the laws that version contains, by name;
- the commit, the platform and the date of the run, as recorded by the
  run's output;
- that every law of that suite version passed. A run that records a typed
  violation is not a certification; its violations are a report of failure.

It does not assert:

- independent review of the adapter or of the suite;
- coverage of any area with no neutral law, which today is every area in
  the [verdict table](#answer) whose verdict is not "could exist" and the
  parts of those that remain adapter-specific;
- that the suite can refuse every wrong adapter: only the wrong
  implementations shown in the suite's own tests are known to fail it
  (#311 names nine that version 1 passes);
- durability, crash safety, retention or performance;
- that a later suite version is passed.

No registry, badge or signed attestation exists or is planned (#270, out of
scope). "Certified" is a sentence in a result. Elsewhere in the repository the
word has an unrelated narrower sense: a verification report "certifies" the
evidence it names (`tests/blob_verification.rs`).

## Findings and their cards

| Finding | Card |
| --- | --- |
| F1. Read receipts expose no identity, view or range (`src/store/reads.rs:21-23`), so no neutral law can assert a receipt's contents. This includes the receipt checks in #311's nine gaps and the receipt comparison at `durable_laws.rs:75` | #345. Affects #311 |
| F2. The durable frozen-identity read laws are already neutral in form (`serve<R: ContentReads>`) and nothing lifts them: #272 covers staging, #270 covers three other laws | #342 |
| F3. No port can alter stored bytes, so corruption of stored bytes has no neutral law; the existing injectors are crate-private fields and file rewrites. A supplied corrupt record has a public inherent route on each adapter, outside the port | #347 for stored bytes; #348 for the supplied-record route |
| F4. The durable store's pin decodes every record of every segment the catalog names (read, not run), and `admit_chunk` refuses a payload whose hash differs from its identity, so the pin should refuse a corrupt chunk no read selects. Observed since #343: the laws in `tests/golden_file_worldline/durable_unselected_corruption_laws.rs` show the pin refusing it, by checksum and by chunk identity | #343 |
| F5. The port has no operation to interrupt a write or reopen a store, so a neutral recovery law has no preconditions. The crash cards cover the durable contract only | #344 for the neutral residue; #119, #123, #221 own the durable contract |
| F6. "Invisible until commit" is unobservable through `ContentStaging` on one store, from the signature | #272 (its test plan names the risk) |
| F7. `ContentStaging::commit` and `contains_blob` leave open whether a durable commit must retain; `BlobMissing` carries two meanings | #341; touches #82 |
| F8. Three planned refusal vocabularies (#270, #272, #273) with no single owner; classes versus variants is undecided | #346 |
| F9. No single test runs one corpus case through both adapters; the Worldline and layout laws run per adapter | #120 |
| F10. #270 and #272 cite `src/store/reference_port_tests.rs`, which does not exist at this commit; the file is `src/adapters/reference/port_law_tests.rs` | Correction only; no card |

Seven findings (F1 to F5, F7 and F8) name a filed task. F6 and F9 name an
existing card, and F10 needs none.

## Limits

- Pull request #307 was not read; its `tests/read_law_conformance/` and the count of 18 wrong adapters are cited from the coordinator.
- The counts are path predicates over a text search at one commit. A test
  generated by a macro would not match. The program finds 1710, the same
  total as `git grep -c -E '#\[test\]'` summed over the same files.
- Only the tests named in the tables were read. The path-matched counts are
  upper bounds for "tests about this area".
- The crash matrix was not run, so no case total is stated.
- No code was built or run. Nothing here is a test result.
- The line `src/adapters/reference/mod.rs:3-5` is the reference store's own contract.
  This page did not check that every reference API honours it.
- The move to `src/adapters/reference` (#306) is on `main` and was not read.
  Paths here name the moved files; line numbers are those at the pinned
  commit.

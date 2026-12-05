# Catalog-Protocol Requirements, Compatibility, and Evidence

This page owns the segment, catalog, publication, and stage-recovery
requirement ledger, its compatibility boundary, security nonclaims, and golden
evidence for the [Keep store format](README.md). The store, retention,
initialization, and portability ledger is [Requirements and
evidence](requirements.md).

## Requirement ledger

<!-- markdownlint-disable MD013 -->

| ID | Requirement | Design evidence | Status |
| --- | --- | --- | --- |
| `KEEP-STORE-001` | Segment, record, seal, catalog, entry, and head have exact versioned canonical grammars | Field tables and golden artifacts | Specified in #14 |
| `KEEP-STORE-002` | Every persistent integer is fixed-width big-endian and checked | Canonical primitives and bounds | Specified in #14 |
| `KEEP-STORE-003` | Checksums and physical digests use named domain-separated preimages | Checksum formulas and fixture oracle | Specified in #14 |
| `KEEP-STORE-004` | Sealed segments and published catalogs are immutable | State model and publication protocol | Specified in #14 |
| `KEEP-STORE-005` | Logical identity is separate from physical location | Record and catalog entry grammars | Specified in #14 |
| `KEEP-STORE-006` | Catalog ordering and duplicate refusal are deterministic | Catalog-entry rules | Specified in #14 |
| `KEEP-STORE-007` | Publication has explicit flush, sync, no-clobber link, unlink, head-replacement, and directory-sync order | `KEEP-CRASH-001`–`026` | Specified in #14 |
| `KEEP-STORE-008` | File presence alone proves no state | Core law and visibility table | Specified in #14 |
| `KEEP-STORE-009` | Writer exclusion uses one persistent kernel-managed lock | Writer-exclusion contract | Specified in #14 |
| `KEEP-STORE-010` | Readers observe one complete immutable generation | Reader-snapshot protocol | Specified in #14 |
| `KEEP-STORE-011` | Opening is observational and recovery is explicit | Recovery protocol | Specified in #14 |
| `KEEP-STORE-012` | Required recovery classes remain distinct | Recovery classification ledger | Specified in #14 |
| `KEEP-STORE-013` | Ambiguous or corrupt durable state is refused | Recovery and refusal order | Specified in #14 |
| `KEEP-STORE-014` | Memory, record, segment, and catalog sizes are bounded | Bounds table | Specified in #14 |
| `KEEP-STORE-015` | Unsupported filesystem semantics fail closed | Platform contract | Specified in #14 |
| `KEEP-STORE-016` | No Echo, Graft, Git, or application policy enters the protocol | ADR-0005 and physical namespace | Specified in #14 |
| `KEEP-STORE-017` | Catalog locations equal verified top-level segment-record spans | Catalog-entry admission | Specified in #14 |
| `KEEP-STORE-018` | Truncated-stage discard has explicit unlink and directory-sync crash boundaries | `KEEP-CRASH-027`–`028` | Specified in #14 |
| `KEEP-STORE-019` | Leftover next-head recovery either finalizes an exact successor or discards explicit evidence durably | `KEEP-CRASH-025`–`026`, `029`–`030` | Specified in #14 |
| `KEEP-STORE-021` | Explicit recovery completes a durable fixed-name stage into its immutable pool without publishing a head | `KEEP-CRASH-008`–`012`, `016`–`020` | Specified in #14 |
| `KEEP-STORE-022` | Every normal open (`FilesystemStoreAdmission::reopen`, `FilesystemCatalogSnapshot::load`, `FilesystemRetentionSnapshot::load`, `DurableSnapshot::open`, and `DurableStore::open` at each snapshot it pins) requires a typed expectation choice with no default; an expected catalog refuses any other published catalog, or none, with the expected and observed values, and an expectation rebuilt from a recorded generation and digest behaves as the original. Recovery tools, verification loads, initialization, and the repository-task reopen take no expectation, so their callers do not get this check | `tests/single_format/expectation_laws.rs`; after process death in the gated writer, the catalog recorded before the publication refuses at generation two in every `retained-catalog` crash case and admits at generation one in those that recover by republication (`xtask/src/durability_crash_matrix/restart/recorded_catalog.rs`) | Implemented in #198 |
| `KEEP-STORE-023` | Every mix of two adjacent quiescent published states, and each nonempty file at half length over the newer state, refuses or returns exactly the bytes an identity names | `every_mix_of_two_quiescent_published_states_refuses_or_returns_exact_bytes` and `a_half_length_copy_of_any_one_file_over_the_newer_state_refuses_or_returns_exact_bytes` in `tests/single_format/torn_copy_laws.rs`; a refusal counts only with a typed absent-or-malformed cause | Implemented in #198 for these cases; a copy holding an in-flight stage, other truncation lengths, and tears over the older state are untested |

<!-- markdownlint-enable MD013 -->

## Segment implementation evidence

The issue #15 boundary implements immutable segment creation and admission. It
does not claim catalog publication, namespace durability, restart recovery,
retention, or garbage collection.

<!-- markdownlint-disable MD013 -->

| ID | Implemented requirement | Executable evidence | Status |
| --- | --- | --- | --- |
| `KEEP-SEGMENT-001` | Segment, record-header, record, and seal codecs match the frozen version-1 bytes exactly | `tests/segment_header.rs`, `tests/segment_record_header.rs`, `tests/segment_record.rs`, `tests/segment_seal.rs` | Implemented in #15 |
| `KEEP-SEGMENT-002` | Staged and sealed writer states are distinct, consuming types | `tests/segment_writer.rs` | Implemented in #15 |
| `KEEP-SEGMENT-003` | Short, interrupted, zero-progress, invalid-count, storage, permission, flush, and synchronization failures retain exact phases and offsets | `tests/segment_writer/write_contract_laws.rs`, `tests/segment_writer/refusal_laws.rs`, `tests/segment_writer/durability_laws.rs` | Implemented in #15 |
| `KEEP-SEGMENT-004` | Complete-segment admission verifies bounds, framing, checksums, logical identities, duplicate refusal, terminal state, and physical digest before exposure | `tests/segment.rs`, `tests/segment/identity_laws.rs`, `tests/segment/framing_laws.rs` | Implemented in #15 |
| `KEEP-SEGMENT-005` | The public sealed receipt exposes no mutable stage handle, including with repository-task observation enabled | `src/adapters/sealed_segment.rs` compile-fail law; `tests/observed_segment_stage.rs`; [capability evidence](../../testing-evidence/sealed-stage-observation.md) | Production API implemented in #15; repository-task escape removed for #146 |
| `KEEP-SEGMENT-006` | Malformed, unsupported, partial, conflicting, and corrupt input returns boundary-typed errors | `tests/segment_header/mutation_laws.rs`, `tests/segment_record_header/framing_laws.rs`, `tests/segment_seal/framing_laws.rs`, `tests/segment/identity_laws.rs` | Implemented in #15 |
| `KEEP-SEGMENT-007` | Record, nested-layout, segment-length, and temporary identity-index allocation remain explicitly bounded | `tests/segment_memory.rs`, `tests/segment_record_memory.rs`, `tests/segment_seal_memory.rs` | Implemented in #15 |
| `KEEP-SEGMENT-008` | Filesystem staging uses exclusive fixed-name creation and never enumerates storage as a content index | `tests/segment_filesystem_stage.rs`, `src/adapters/filesystem_segment_stage.rs`; [public-stage evidence](../../testing-evidence/public-filesystem-stage.md) covers exclusive creation, not an independent enumeration audit | Implemented in #15; public admission integration added for #147 |
| `KEEP-SEGMENT-009` | Every implemented write and durability phase has deterministic fault injection, while dropped unsealed stages preserve recovery evidence | `tests/segment_writer/` owns phase injection; `tests/segment_filesystem_stage.rs` owns public filesystem drop/prefix evidence | Implemented in #15; public admission integration added for #147 |
| `KEEP-SEGMENT-010` | Every public segment-format parser boundary is fuzzed from canonical deterministic seeds | `fuzz/fuzz_targets/segment_format.rs`, `xtask/src/fuzz_seed_corpus/segment_seeds.rs` | Implemented in #15 |

<!-- markdownlint-enable MD013 -->

## Catalog implementation evidence

Issue #16 implements catalog-generation admission, writer-locked filesystem
publication mechanics, and immutable reader snapshots. Publisher construction
now requires the single-format `FilesystemStoreAdmission` (#198), which
admits the platform, namespace, and `FORMAT` marker under the writer lock. Explicit
recovery is implemented in issue #17; its evidence is the recovery table
below.

<!-- markdownlint-disable MD013 -->

| ID | Implemented requirement | Oracle | Executable evidence | Status |
| --- | --- | --- | --- | --- |
| `KEEP-CATALOG-001` | `CatalogGeneration` admits positive values and refuses overflow when deriving a successor | Checked scalar model | `tests/catalog_generation.rs` | Implemented in #16 |
| `KEEP-CATALOG-002` | Catalog and publication-head codecs reproduce every frozen version-1 artifact and refuse noncanonical bytes; catalog checksum and digest admission precede entry semantics | Independent golden corpus and mutation precedence oracle | `tests/catalog.rs`, `tests/catalog/integrity_laws.rs`, `tests/publication_head.rs` | Implemented in #16 |
| `KEEP-CATALOG-003` | Catalog entries are sorted by logical identity and duplicate keys are refused independently of input order | Ordered reference map | `tests/catalog.rs`, `tests/catalog/ordering_laws.rs` | Implemented in #16 |
| `KEEP-CATALOG-004` | Every catalog location equals a verified top-level record span in the exact named segment; construction and admission require every supplied segment to be referenced, and admission scans each referenced segment once | Golden artifacts for binding; for the single scan, the format-specified records of one pass (identity, offset and length), compared as a multiset with the records the decoder completes during one admission | `tests/catalog_encoding.rs`, `tests/catalog_locations.rs`, `src/adapters/catalog_admission_scan_cost_tests.rs`; measured quantity, calibration and blind spots in [scan-cost evidence](../../testing-evidence/catalog-admission-scan-cost.md) | Implemented in #16; runtime scan-cost evidence for accepted chunk-record admissions in #168 |
| `KEEP-CATALOG-005` | Publication admits only the exact expected successor and reports expected and observed generation and digest on staleness | Generation transition model | `tests/catalog_transition.rs` | Implemented in #16 |
| `KEEP-CATALOG-006` | A reader retains one complete catalog generation and never combines it with a concurrent head | Immutable snapshot model | `tests/catalog_snapshot.rs` | Implemented in #16 |
| `KEEP-CATALOG-007` | Retained kernel locks on the pinned store root and persistent writer file exclude a second cooperative writer even if the directory entry is replaced; neither lock is deleted on release, and lock ownership alone cannot construct a publisher without platform admission | Multi-handle lock model, replacement fixture, and public unsupported-platform refusal | `tests/catalog_writer_lock.rs`; the `compile_fail` doctests on `FilesystemCatalogPublisher::open` and `FilesystemRetentionPublicationAuthority::open` refuse a bare `FilesystemWriterLock`; `initialization_refuses_an_unsupported_platform_before_any_mutation` in `tests/single_format.rs`; historical [admission evidence](../../testing-evidence/catalog-platform-admission.md) | Implemented in #16; replacement-hardened in #17; repository-task admission corrected for #150; single-format admission since #198 |
| `KEEP-CATALOG-008` | Segment, catalog, and head publication follows the documented synchronization order; retained fixed-name recovery state refuses before mutation; an absent head requires empty immutable pools; retry of an already-current candidate performs no publication mutation and re-synchronizes the root | Fault-recording port and filesystem fixtures | `tests/catalog_publication.rs`, `src/adapters/filesystem_catalog_publisher_tests.rs` | Implemented in #16 |
| `KEEP-CATALOG-009` | Restart loading refuses corrupt, unsupported, noncanonical, dangling, and conflicting catalog state | Corruption matrix | `tests/catalog_restart.rs` | Implemented in #16 |
| `KEEP-CATALOG-010` | Model-based transitions and lookups agree with a deterministic `BTreeMap` catalog | Boring reference catalog | `tests/catalog_model.rs`, `tests/catalog_model/generated_histories.rs`, `tests/catalog_model/transition_refusals.rs`; bounded oracle and calibration in [model evidence](../../testing-evidence/catalog-model-histories.md) | Implemented in #16; generated model evidence in #166 |
| `KEEP-CATALOG-011` | Every public catalog and publication-head parser boundary is fuzzed from canonical deterministic seeds | Canonical generation-1, generation-2, and bundle artifacts | `fuzz/fuzz_targets/catalog_format.rs`, `xtask/src/fuzz_seed_corpus/catalog_seeds.rs` | Implemented in #16 |

<!-- markdownlint-enable MD013 -->

## Recovery implementation evidence

Issue #17 implements crash injection and explicit recovery in independently
reviewable slices. The first slice freezes executable crash-point identity and
sequence ownership. The second slice establishes the ordered initialization
state machine and exact failure phases. The third slice binds that state
machine to a fail-closed Linux ext4 adapter and canonical namespace. These
slices now also classify canonical recovery names before opening artifact
bytes, bind materialized bytes back to prior stage evidence, and dispatch
complete caller-supplied fixed-stage bytes through their name-selected
classifiers. An exact truncation assessment may now authorize one
evidence-bound, retry-safe discard through a semantic storage port. These
slices now bind that discard to pinned writer-authorized filesystem storage.
A complete segment or catalog assessment may now authorize an owned,
evidence-bound valid-orphan transition through a semantic storage port, and
the filesystem completer now binds that transition to pinned writer-authorized
storage. A complete next-head assessment and exact transitive catalog snapshot
may now authorize a transition-checked finalization through a semantic storage
port, and the filesystem finalizer binds that transition to pinned
writer-authorized storage. These slices now include reusable-stage continuation
and the complete process-death crash matrix. Retention, compaction, garbage
collection, and host-power-loss simulation remain outside this protocol:
retention belongs to the [retention records](retention.md) of the store
format, and compaction and garbage collection are tracked in issue #21. The
process-death matrix does not establish host-power-loss behavior; that
requires separate filesystem and device fault evidence.

<!-- markdownlint-disable MD013 -->

| ID | Implemented requirement | Oracle | Executable evidence | Status |
| --- | --- | --- | --- | --- |
| `KEEP-RECOVERY-001` | Crash identifiers `KEEP-CRASH-001` through `KEEP-CRASH-030` form one contiguous typed vocabulary of catalog-protocol boundaries, map to the exact owning protocol sequence, and admit an occurrence counter only for record append; the retired `KEEP-CRASH-031`–`035` name no boundary | Ordered identifier-and-sequence ledger | `xtask/tests/durability_crash_point_contract.rs` | Implemented in #17 |
| `KEEP-RECOVERY-004` | Writer authority is returned only when the locked handle still has the exact device and inode resolved by the canonical `writer.lock` entry after kernel acquisition | Deterministic replacement through the shared authority-producing acquisition boundary; calibrated ignored-refusal mutant | `src/adapters/filesystem_writer_lock_tests.rs`; [acquisition evidence](../../testing-evidence/writer-acquisition-identity.md) | Implemented in #17; acquisition-boundary evidence strengthened in #169 |
| `KEEP-RECOVERY-005` | Recovery counts the root and three protocol directories in fixed order before retaining names, refuses at the configured or protocol entry ceiling with the exact observed-at-least count, then returns one duplicate-free inventory sorted by namespace and raw name bytes | Fault-recording inventory port | `tests/recovery_inventory.rs` | Implemented in #17 |
| `KEEP-RECOVERY-006` | Filesystem inventory pins the admitted root and protocol directories without following links, verifies child-directory identity before and after scanning, stops each count at the remaining global budget plus one, preserves raw Linux entry-name bytes, and performs no protocol mutation | Capability-relative filesystem fixture | `src/adapters/filesystem_recovery_inventory_tests.rs`, `tests/recovery_inventory.rs` | Implemented in #17 |
| `KEEP-RECOVERY-007` | Name classification requires every root entry of an initialized single-format store, admits only fixed protocol names and canonical pool coordinates in their owning namespaces, refuses simultaneous fixed recovery stages before artifact reads, and moves a refused raw name without duplicating its allocation | Canonical-name matrix and allocation counter | `tests/recovery_name_classification.rs`, `tests/recovery_name_classification_memory.rs` | Implemented in #17 |
| `KEEP-RECOVERY-008` | Stage evidence is fingerprinted through a zero-allocation bounded streaming reader under the named recovery domain; metadata and observed bytes cannot exceed the name-selected protocol maximum, and failures retain exact stage and offset | Independent framing oracle, adversarial reader matrix, and allocation counter | `tests/recovery_stage_fingerprint.rs`, `tests/recovery_stage_fingerprint_memory.rs` | Implemented in #17 |
| `KEEP-RECOVERY-009` | Filesystem stage observation uses the pinned inventory capability, never follows a fixed-stage link, admits only regular files, and refuses entry replacement or length drift after bounded fingerprinting | Capability-relative replacement fixtures | `src/adapters/filesystem_recovery_stage_tests.rs` | Implemented in #17 |
| `KEEP-RECOVERY-010` | Whole-byte segment-stage classification distinguishes a validated reusable prefix, a complete admitted immutable segment, and exact header, record, or seal truncation only while every available fixed-framing byte remains canonical and the complete records before the boundary hold no duplicate identity; proven partial-framing corruption, complete-looking corruption, duplicates, and resource-limit excess remain typed refusals | Exhaustive available-framing-byte, canonical prefix, and corruption matrix; exhaustive bounded record-sequence and incomplete-tail sweep | `tests/recovery_segment_classification.rs`, `tests/recovery_segment_classification/*.rs`, `tests/recovery_partial_seal.rs`, `tests/recovery_partial_seal/*.rs`, `tests/recovery_duplicate_tail.rs`, `tests/recovery_duplicate_tail/*.rs` | Implemented in #17; partial-seal framing correction in #171 ([evidence](../../testing-evidence/partial-seal-corruption.md)); duplicate refusal before incomplete tails in #173 ([evidence](../../testing-evidence/duplicate-tail-refusal.md)) |
| `KEEP-RECOVERY-011` | Whole-byte catalog and next-head stage classification distinguishes exact fixed-header, declared-body, and fixed-width truncation from complete canonical bytes only while every available fixed-framing byte remains canonical; proven partial-framing corruption, complete-looking corruption, and oversize remain typed format or metadata refusals | Exhaustive available-framing-byte, canonical publication-artifact truncation, and corruption matrix | `tests/recovery_publication_stage_classification.rs`, `tests/recovery_publication_stage_classification/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-012` | Read-only semantic assessment admits materialized stage bytes only when the canonical-name stage, exact observed length, and `KEEP:RECOVERY:STAGE\0` fingerprint equal prior evidence, then dispatches through the name-selected segment, catalog, or next-head classifier | Evidence-binding mutation matrix and canonical stage assessments | `tests/recovery_stage_assessment.rs`, `tests/recovery_stage_assessment/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-013` | Explicit discard plans only from an exact truncation assessment, retains the observation evidence and typed truncation reason, refuses changed evidence without mutation, synchronizes the name-selected parent after exact removal or admitted absence, and returns a receipt only after synchronization | Truncation-planning, evidence-drift, operation-order, and retry matrix | `tests/recovery_stage_discard.rs`, `tests/recovery_stage_discard/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-014` | Filesystem discard retains root and `writer.lock` authority, pins every protocol directory, never follows a fixed-stage link, revalidates bounded fingerprint and entry identity before unlink, refuses drift without mutation, and synchronizes the typed parent after removal or admitted absence | Exact removal, absent retry, mismatch, symlink, replacement, and writer-exclusion matrix | `src/adapters/filesystem_recovery_stage_discard_tests.rs`, `src/adapters/filesystem_recovery_stage_discard_tests/fixture.rs` | Implemented in #17 |
| `KEEP-RECOVERY-015` | Immutable-pool completion plans only from exact complete segment or catalog assessments, owns bounded evidence and validated coordinates, re-synchronizes an exact present stage before linking, verifies an existing pool entry before admission, synchronizes the pool before exact stage removal, synchronizes staging before receipt, accepts completed retries, and never finalizes a head | Complete-only planning, operation-order, staged-file-sync, pool-conflict, and retry matrix | `tests/recovery_stage_completion.rs`, `tests/recovery_stage_completion/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-016` | Filesystem completion retains root and `writer.lock` authority, pins every protocol directory, re-synchronizes and re-fingerprints exact stage evidence before no-clobber link, never follows stage or pool links, verifies exact pool evidence before removal, preserves conflicting and replaced entries, accepts exact stage/pool, reappeared-stage, and pool-only retries, and returns only after pool and staging synchronization | Segment/catalog completion, three retry states, conflict, link, replacement, stale-evidence, missing-artifact, and writer-exclusion matrix | `src/adapters/filesystem_recovery_stage_completion_tests.rs`, `src/adapters/filesystem_recovery_stage_completion_tests/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-017` | Next-head finalization plans only from an exact complete `head.next` assessment and its matching complete transitive catalog snapshot, admits only generation one over an uninitialized root or the exact successor of an expected current snapshot, synchronizes a ready candidate before atomic replacement, accepts an already-finalized retry, and returns a receipt only after root synchronization | Snapshot-coordinate, transition, candidate-sync, operation-order, fault-stop, and post-replacement retry matrix | `tests/recovery_next_head_finalization.rs`, `tests/recovery_next_head_finalization/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-018` | Filesystem next-head finalization retains root and `writer.lock` authority, pins every protocol directory, revalidates namespace identity and exact stage evidence around bounded complete current and candidate loads, synchronizes and reverifies the exact candidate before atomic replacement, refuses current drift, missing or reappeared candidates, links, corrupt transitive views, and namespace replacement, and returns only after root synchronization | Initial and successor finalization, exact retry, candidate-sync, evidence-drift, missing, link, corruption, namespace-replacement, current-drift, and writer-exclusion matrix | `src/adapters/filesystem_recovery_next_head_finalization_tests.rs`, `src/adapters/filesystem_recovery_next_head_finalization_tests/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-019` | Reusable-segment continuation plans only from an exact reusable `current.seg` assessment within the selected record policy, consumes the storage authority that reopens the stage, re-admits the complete materialized prefix against prior evidence, rebuilds digest and duplicate-identity state, and returns the ordinary append-only stage without rewriting admitted bytes | Reusable-only planning, policy refusal, changed-evidence, storage-failure, duplicate-identity, append, seal, and independent decode matrix | `tests/recovery_segment_resume.rs`, `tests/recovery_segment_resume/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-020` | Filesystem reusable-segment continuation retains root and `writer.lock` authority in the returned stage, pins every protocol directory, opens `current.seg` read-write without following links or truncation, bounds and re-admits its complete bytes, recomputes exact evidence immediately before handoff, revalidates entry identity after reading, positions the handle at the exact validated append boundary, refuses missing, changed, linked, replaced, or namespace-drifted evidence, and preserves the prefix on append or empty seal | Empty and nonempty continuation, writer exclusion, missing, changed evidence, link, namespace replacement, writable-handoff entry or byte replacement, append, seal, and independent decode matrix | `src/adapters/filesystem_recovery_segment_resume_tests.rs`, `src/adapters/filesystem_recovery_segment_resume_tests/*.rs` | Implemented in #17 |
| `KEEP-RECOVERY-021` | Every crash point has exact before, during, and after coordinates; each child initializes a single-format store and executes the production segment-writing, gated catalog-publication, or recovery-discard protocol through the writer's own observers; a deadline-bounded parent receives readiness over a Unix socket, retains that socket, terminates the isolated child process group, and independently verifies the exact Golden File Worldline namespace, bytes, hard-link identity, committed `FORMAT` marker, recovery admission of the residue, recovery-stage class, immutable-artifact admission, generation, and visible chunk after restart | Production protocol driver, ordered 90-case model, independent expected-state model, production recovery classifiers, production restart loader, and explicit debug/optimized CI commands | `xtask/tests/durability_crash_production_contract.rs`, `xtask/tests/durability_crash_case_contract.rs`, `xtask/tests/durability_crash_process_contract.rs`, `xtask/src/durability_crash_matrix/`, `.github/workflows/ci.yml` | Implemented in #17 |

<!-- markdownlint-enable MD013 -->

## Compatibility and format changes

The byte grammars, magic values, field widths and order, endianness, kinds,
flags, algorithm coordinates, bounds, checksum domains, catalog ordering,
physical-name grammar, generation law, crash-point identifiers, publication
order, and recovery classifications are compatibility commitments.

Changing any of them changes the store format. Before the first release that
regenerates the affected golden fixtures and needs no conversion; after it, a
format change ships ADR-0010's separately invoked upgrade tool, which writes a
new store from the old one and never converts or reinterprets existing bytes
in place. The format definition (`definition.tsv`) does not yet enumerate
these segment, catalog, and head grammars, so its digest does not change when
they do; that binding is not claimed.

Logical `BlobId`, `ChunkId`, and `LayoutId` remain stable when their exact
logical bytes and canonical plans remain unchanged.

## Security and privacy

Version 1 provides integrity checks, not writer authentication or
confidentiality. Logical identities, lengths, record boundaries, catalog
membership, and physical reuse are visible metadata. An attacker controlling
all bytes can recompute unkeyed checksums.

All path operations are capability-relative and no-follow. Untrusted counts
and lengths are bounded before allocation. Diagnostics retain expected and
observed typed coordinates but do not include plaintext payloads, unbounded
paths, secrets, or terminal control characters.

## Golden evidence

The
[durable segment-store corpus](../../../conformance/segment-store/v1/README.md)
contains:

- an empty sealed segment;
- a one-byte chunk segment bound to an existing independent `ChunkId`;
- catalog generation 1 naming its exact physical record;
- a publication head naming that exact catalog;
- catalog generation 2 naming the generation-1 digest as its exact
  predecessor, plus its publication head;
- a two-record segment carrying the chunk and its canonical flat layout;
- a two-entry catalog proving chunk-before-layout order and checked offsets;
- a publication head naming that cross-kind catalog;
- exact canonical bytes, checksums, physical digests, lengths, counts, and
  offsets; and
- the complete `KEEP-CRASH-001`–`KEEP-CRASH-030` transition ledger.

The test-only Rust oracle reconstructs every artifact directly from these
tables and formulas. The issue #15 segment implementation matches the frozen
segment corpus and adds parser fuzzing and corruption evidence. Issue #16
matches the catalog and publication-head corpus, executes the documented
publication order through a real filesystem adapter, reconstructs exact
immutable restart snapshots, and adds deterministic transition-model and
seeded parser-fuzz evidence. Issue #17 adds platform admission, explicit
recovery, and the process-death crash matrix
(`KEEP-RECOVERY-001`–`KEEP-RECOVERY-021`). Issue #198 runs those 90 cases on
single-format stores and retires the version-1 initializer.

`KEEP-STORE-020`, `KEEP-RECOVERY-002`, and `KEEP-RECOVERY-003` named the
version-1 initializer and its platform-checked reopen. They are retired, never
reused, and mapped to their successors in the
[retirement ledger](retired-identifiers.md).

The format-local tradeoffs are recorded in the
[colocated rationale](catalog-protocol-rationale.md).

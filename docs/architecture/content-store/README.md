# Content-store port

The content-store port is the backend-neutral contract code writes against
once and runs on any admitted backend. It is two halves, each a Rust trait
in the crate root, and a receipt law enforced by the type system.

## The read half: `ContentReads`

Every admitted view answers the reference store's read laws through one
trait: `contains_blob`, `reconstruct`, `reconstruct_layout`, `read_range`,
and `read_layout_range`. The laws are the reference store's, unchanged:

- every emitted byte is authenticated before it is written;
- an exact layout never substitutes another;
- a range read proves only the chunks the range overlaps and emits exactly
  the requested bytes;
- absence is evidence only against a complete view.

Implemented by the non-durable
[`ReferenceStore`](../reference-store/README.md) and by the fenced
`DurableSnapshot`. Each backend keeps its own receipt and error types as
associated types: the durable receipts carry the view coordinates, the
reference receipts do not, and neither converts into the other.

`contains_blob` is fallible because a durable view answers membership by
admitting retained roots, which can fail; the reference store names
`Infallible`. `Ok(false)` is evidence of absence only against a complete
view.

The durable implementation forwards to the snapshot's inherent reads. It
adds no verification, fence, or allocation, and the snapshot keeps its
collector fence for as long as the caller holds it.

## The write half: `ContentStaging` and `StagedContent`

`ContentStaging::stage(source, limits)` chunks, hashes, and holds an
unknown-length source without making anything visible;
`stage_expected(source, expected, limits)` additionally refuses when the
complete source does not hash to `expected`, naming both identities.
`StagingLimits` carries a `LayoutEntryLimit` and a `StagedByteLimit`. The
byte limit is checked before each read is hashed, chunked, or staged, and
the refusal (`IngestionError::ByteLimitExceeded { limit, accepted,
incoming }`) says how far the source was admitted and what pushed it over.
The refused read has already been copied into the fixed 8 KiB read buffer;
nothing past the limit enters staged work.

A staging borrows its store (`ContentStaging::Staged<'store>`), so the
store cannot change underneath it and `StagedContent::commit(self)` needs
no second reference: it makes the staging visible, or leaves it invisible,
and returns a `CommitReceipt` naming the target and the exact committed
layout.

Only the non-durable `ReferenceStore` implements the write half, through
`ReferenceStagedContent`, and it stays honest about being non-durable:
process death loses everything in it, and no port method claims otherwise.
No durable writer implements it yet; bounded durable ingestion is
tracked by [#82](https://github.com/flyingrobots/keep/issues/82).

## Moving bytes out and between

The [transfer pipeline](pipeline.md) moves authenticated bytes from any
`ContentReads` view into a `TransferSink` as verified segments under a
window and a cancellation signal, and `copy_layout` moves a blob from any
`TransferSource` into any `ContentStaging` destination without buffering it.
Where it lives and why is recorded in the [rationale](rationale.md).

## The receipt law

A non-durable receipt can never stand where a durable one is required. The
port does not name a common receipt type; each backend's receipt is its own
type, so the substitution is a compile error. `src/store/mod.rs` pins this
with a `compile_fail` doctest that hands a `ReconstructionReceipt` to a
function taking a `DurableReconstructionReceipt`.

## Evidence

- `src/store/read_laws` holds the generic read laws: exact reconstruction
  through both entry points with equal receipts, exact ranges plus a
  past-the-end refusal, and absence reported and refused with nothing
  written. Each backend supplies a typed refusal oracle, so the laws
  recognise exact variants rather than any error, and each law reports a
  broken requirement as a typed `ReadLawViolation` instead of panicking.
  They are published as `keep::conformance::read_laws` behind the
  `adapter-conformance` feature; [Hold an adapter to the read
  laws](read-laws.md) is the page for adapter authors.
- The reference backend runs them in `src/adapters/reference/port_law_tests.rs`;
  the durable backend runs them over the migrated one-zero corpus in
  `src/adapters/retention/durable_port_law_tests.rs` on admitted Linux ext4.
- `tests/read_law_conformance.rs` runs the published laws from outside the
  crate against the reference store, a durable snapshot on Linux and
  macOS, and an adapter the test defines; that adapter, made wrong in one
  way per requirement, shows each typed violation.
- `tests/content_store_port.rs` runs the reference backend from outside the
  crate through the port alone: round trip, byte-limit refusal before
  anything is visible, the exact entry-limit refusal, and expected-identity
  mismatch.

## The differential read law

`tests/differential_read_histories.rs` applies one generated history of
read operations, through `ContentReads` alone, to a `ReferenceStore` and to
a `DurableSnapshot` that hold the same generated contents, and requires
that a caller cannot tell the two apart at any step. Neither adapter is the
oracle. A disagreement is a finding about the pair: the law reports both
observations, the first divergent step by index, and a reduced history that
still reproduces it. Do not make the law pass by excluding the observation
that differs.

Compared at every step:

- the membership answer;
- every byte the output accepted, on success and on refusal;
- how many times the read flushed the output (a read does not flush the
  caller's writer, on either adapter);
- the receipt fields both adapters promise: target, exact layout identity,
  requested range and emitted length;
- the refusal, as a typed class with its payload: absent blob, absent
  layout, range out of bounds (with the range and the target length), and
  an output that stalled or failed (with the layout, the accepted length
  and the kind of the caller's error).

Before the history, the identities in the reference store's commit receipts
are required equal to the identities the durable test builder derives for
the same contents; no durable writer returns a commit receipt yet, so that
comparison has no durable store on its right-hand side. The durable snapshot
itself is then required to hold every stored content, reconstruct it to its
source bytes under a receipt naming those identities, and hold no absent
one, before the first step runs. After the history, the same holds on both
adapters.

Not compared, with the reason:

| Excluded | Reason |
| --- | --- |
| `DurableView` on durable receipts | Evidence of the pinned catalog and retention head; it has no in-memory equivalent, and the durable read laws own it. |
| Error types, their `Display` text and `source()` shape | The durable adapter boxes the domain errors by design; the class and payload are what a caller acts on. |
| The message and inner value of an output error | They belong to the caller's writer; only the kind is compared. |
| How an adapter partitions its `write` calls | The contract is the accepted prefix, which the generated outputs measure independently of call sizes. |
| Time, allocation and I/O counts | Not observable through the port. |

Not generated, so not exercised:

| Not generated | Reason |
| --- | --- |
| A range whose end overflows | `ByteRange::new` refuses it at construction, so it never reaches either store. |
| An identity that is not canonical text | Parsing refuses it before a store sees it. A layout identity must claim a whole number of entries, so its longer-length near miss claims one more entry. |
| An output that is interrupted, partitions its writes, or over-reports | The per-adapter output laws cover those. Here an output accepts everything, stalls, fails a write, or fails a flush. |
| An error no read can provoke over an intact store | Corruption, a missing chunk, a view that cannot be re-admitted, a membership failure. If one occurs it is not skipped: an error outside the shared classes fails the law as unclassified, even when both adapters return it. |

The history is a function of a constant seed. Three seeds run; each
generates five stored contents (empty, one byte, one chunk, multi-chunk,
and a prefix of the multi-chunk content that shares its first chunk) and
four real contents left out of both adapters. A history is 384 steps:

- 95 enumerated steps: each of the five methods asked about each of 19
  identities (the five stored, the four absent, and two near-miss forms of
  every stored one: the same digest claiming a longer length, and the same
  length under another digest), as a whole read into an unbounded output;
- 171 class combinations, once each: method, identity class, range class
  (empty at the start, inside, at the end and past the end; interior;
  chunk-straddling; suffix; whole; ending or starting past the end; at the
  largest coordinate) and output behaviour (unbounded, stalling, failing a
  write, failing a flush). An identity no adapter holds is refused before a
  byte is written, so its output behaviour is varied for whole reads only;
- 118 further steps drawn from the combinations that complete a read of at
  least one stored byte.

In every history 144 of the 384 steps name an identity no adapter holds,
32 are refused as out of bounds, and 26 of the successful range reads are
of empty ranges. For the first seed that leaves 43 completed
reconstructions and 115 completed range reads of at least one byte; every
seed completes the multi-chunk reconstruction through both entry points.
Identities are enumerated for whole reads only: which content a partial
range, an out-of-bounds range or a bounded output is drawn against is
sampled by the seed. The generator is in-repository code; no
property-testing dependency is admitted.

What the law cannot see:

- Writes. No durable writer implements `ContentStaging`
  ([#82](https://github.com/flyingrobots/keep/issues/82)), so the durable
  store is built by `tests/support/populated_store.rs` from public
  production entry points and only reads are differential. A divergence can
  therefore come from that builder, and the report says so. Write histories
  are [#274](https://github.com/flyingrobots/keep/issues/274).
- Durable behaviour with no in-memory equivalent: opening, fencing,
  namespace admission, recovery, and content that is catalogued but not
  retained. Each is assessed through its own contract.
- A blob with more than one committed layout: one storage profile is
  registered, so every content has exactly one.
- A misreading both adapters share. They use the same domain read cores
  and the same identity derivation. `specified_read_examples.rs` in the
  same target states eighteen outcomes from the contract and the source
  bytes and requires them of both adapters; the per-adapter laws with
  independent oracles remain necessary.

The fault-detection laws in the same target show the comparison can fail:
the reference store with one seeded fault (a range that loses its final
byte under an unchanged receipt, an out-of-bounds range refused as absence,
a blob matched by digest alone, a membership answer that alone accepts a
near miss, a range read that flushes its output, an error outside the
shared classes) is reported at the first step the fault affects and reduced
to one step. The reduction starts from the first divergent step when that
step diverges alone; it is a budget-bounded reduction, not a minimum (a
failed deletion is not retried after later deletions or simplifications, and
the reducer rejects untried any candidate longer than its remaining replay
budget), and can show a different divergence when two faults are present.

## Provenance

This port was first written on the closed PR #107 branch
(`feature/roadmap-m4-tasks`, commits `0d300db` and `ee4ef54`) and salvaged
onto main with two changes: `contains_blob` became fallible to match the
durable snapshot main implements, and the generic laws assert typed
refusals instead of bare errors. The branch's `ChunkSink` generalization
of the streaming core is not included because nothing on main consumes it
yet; it travels with the durable ingestion port.

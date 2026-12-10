# Golden File Worldline v1

The Golden File Worldline is Keep's first implementation-independent
conformance story. It proves exact logical byte identity and the behavior of a
bounded reference model. It deliberately does not claim physical storage.

The authoritative machine-readable corpus is under
[`conformance/golden-file-worldline/v1/`](../../conformance/golden-file-worldline/v1/).

## Scope

Version 1 establishes these semantic laws:

1. exact bytes produce the ADR-0001 `BlobId`;
2. canonical text and binary forms name the same validated identity;
3. changing input read partitions does not move identity;
4. an exact, immutable `BlobId -> bytes` reference mapping returns the named
   bytes or refuses;
5. admitting nearby state B does not mutate previously admitted state A;
6. claimed A identity with B bytes is a content mismatch;
7. refusing that substitution has no model side effect, and A remains exactly
   readable afterward;
8. absence, malformed identity, unsupported rules, and content mismatch remain
   distinct outcomes.

The ordered semantic worldline is:

```text
empty model
  -> identify state A
  -> admit exact state A
  -> read exact state A
  -> identify nearby state B
  -> admit exact state B
  -> read exact state A again
  -> read exact state B
  -> refuse state B bytes claimed as state A
  -> read exact state A again after refusal
  -> report a well-formed but absent identity as absent
```

“Admit” and “read” in M1 are reference-model operations. They are not claims
that Keep has shipped a production store.

## Corpus protocol

All tab-separated files are UTF-8 with LF line endings. The first line is a
schema coordinate beginning with `#`. The second line is the exact column
header. Fields may not contain tabs or line breaks. Rows are processed in file
order. Blank lines, duplicate case identifiers, unknown schema coordinates,
unknown source kinds, unknown operations, extra columns, and missing columns
are invalid.

Lengths and offsets are canonical unsigned decimal. Hex is lowercase and has
even length.

Repository source paths use the named
`keep.golden-file-worldline.path/v1` profile:

- the field is a nonempty UTF-8 relative path;
- `/` is the only separator;
- leading, trailing, or repeated `/` bytes are invalid because they create
  empty path segments;
- `.` and `..` segments are invalid;
- a backslash, colon, or NUL is invalid anywhere in the field; and
- the checker rejects rather than normalizes any noncanonical spelling.

This lexical profile is independent of filesystem admission. A canonical path
can still be refused when its target is absent, inaccessible, outside the
corpus capability, or not a regular file. The scoped
[path-profile rationale](../../conformance/golden-file-worldline/v1/rationale.md)
records why version 1 deliberately uses the stricter portable spelling.

The corpus is declarative evidence, not part of a `BlobId` preimage.

### `identities.tsv`

Each row defines exact source bytes and their canonical expected identity.

Source kinds are:

- `empty-v1`: zero bytes; parameter is `-` and repetitions is `1`;
- `file-v1`: exact bytes of the repository-relative parameter path;
- `byte-ramp-v1`: bytes `00` through `ff` in ascending order, repeated the
  declared number of times; parameter is `-`.

No text decoding or newline normalization is performed for a `file-v1` source.
The maximum v1 source is 1,048,576 bytes and the exact total materialized
corpus is 1,048,911 bytes.

### `steps.tsv`

The M1 operation vocabulary is intentionally small:

- `identify`;
- `admit-exact`;
- `read-exact`;
- `verify-claimed-content`;
- `read-absent`.

Every result is a stable machine outcome, not prose.

### `invalid-text.tsv`

Invalid text inputs are encoded as lowercase hex so whitespace and the empty
input remain unambiguous. The expected result names a language-neutral outcome
class. Rust tests map each class to an exact error variant; they never compare
display strings.

### `mutations.tsv`

Mutations are deterministic operations over a named identity or content case.
They cover content bit changes, truncation, appended data, identity-frame magic,
version, algorithm, digest, truncation, and trailing bytes.

The mutation corpus does not claim universal collision freedom. It proves that
these named mutations cannot be accepted as the original identity and relies
on ADR-0001's cryptographic contract for the broader security argument.

### `capabilities.tsv`

Capabilities record the first milestone in which an assertion may become
`required`, together with its owning GitHub issues. A `declared-future` row is
not a skipped or passing test. Promotion to `required` needs separate
executable evidence at the named milestone; it does not enlarge M1's proof
boundary retroactively.

### `capability-evidence.tsv`

Each row names a capability, a repository file under `tests/`, and a test law
in that file that evidences the capability. `cargo xtask conformance-check`
refuses a row whose capability is not `required` in `capabilities.tsv`, and a
row whose file does not define that law as a `#[test]` function, and a row
whose file is not a module of its test crate: the walk follows `mod`
declarations, including `#[path]` ones, from `tests/<crate>.rs`, where
`<crate>` is the first path component under `tests/`. The check is
text-level: it proves the law is spelled in a file the crate declares, not that
`cfg` admits that module, or that the law compiles, runs or asserts what its
name says; the test suites prove that. Moving an evidenced capability back to
`declared-future`, deleting or renaming one of its laws, or removing its
module's `mod` line therefore fails the check. A `required` capability
with no evidence row is refused, so every `required` row names at least one law.

Each capability that was `required` before #361 is bound to laws that test its
own claim, not to one shared scenario:

- `keep.identity.canonical/v1`: every golden vector's public `BlobId`.
- `keep.identity.partition-invariant/v1`: identity across input partitions.
- `keep.model.exact-immutable-map/v1`: the Worldline over the public reference
  store (exact admitted bytes, refused mutations) and its capacity bound with
  atomic refusal.
- `keep.cdc.profile.canonical/v1`: the frozen profile coordinate, and that
  correct bytes do not certify boundaries the profile would not cut. No bound
  law yet shows chunk boundaries unchanged by input partitioning; the identity
  partition law does not prove that.
- `keep.content.exact-public-read/v1`: reads over the durable store, the
  production backend, after reopen: every Worldline identity and range
  reconstructs exactly, and an absent blob or a corrupt selected chunk refuses
  before output. The reference store laws no longer evidence it, since that
  store is not a production read.
- `keep.ingest.bounded-stream/v1`: detector peak heap independent of length.
- `keep.range.minimal-overlap/v1`: range planning selects the minimal ordered
  overlap.

`keep.verification.precise-refusal/v1` is `required` from #361 for exactly
this evidence, through the public durable verification entry points over the
Worldline store holding state A and state B:

- before any mutation, both states verify at every supported blob depth;
- a flipped payload byte in a selected segment refuses the whole store as
  `Corrupt` for the published catalog, for every blob, including one whose own
  chunks are intact, with the exact record checksum cause preserved; per-blob
  attribution with partial catalog admission is deliberately not offered;
- a correctly framed layout whose target contradicts its chunks is `Corrupt`
  for that `BlobId` with the expected and observed `BlobId`s, and the other
  state still verifies completely;
- a removed selected segment is `Missing` naming that segment digest;
- an unsupported depth is `Unsupported` with the exact supported set;
- after each of those refusals the store's files are byte-identical;
- a Worldline view that moves between the store holding state A and the store
  holding states A and B is `Ambiguous` with exactly those two observed
  catalog and retention coordinates, decoded from the stores' own `HEAD` and
  `retention/HEAD` bytes, and both stores stay byte-identical. The schedule is
  replayed through `collect_verification_view` at the observation port: a
  filesystem view that keeps moving can only be produced by racing a writer,
  whose interleaving the public API cannot make deterministic.

This does not claim that every durable structural field has a corruption
mutation asserted through verification reports. That coverage belongs to the
mutation ledgers and to #115.

## Partition plans

Golden vectors use exact bytes, independent of input partitioning. The M1 Rust
harness must calculate each identity using at least:

- the complete source as one update;
- one-byte updates for sources no larger than 256 bytes;
- fixed 4,096-byte updates;
- the repeating sequence `1, 7, 64, 4093, 65536` until exhaustion;
- deterministic generated partition/property cases over varied bytes.

No random seed participates in a golden value.

## Reference model

The M1 model is a deterministic, single-threaded, capacity-bounded
`BTreeMap<BlobId, Vec<u8>>`. It is an oracle for logical behavior only.

By design, its explicitly named methods materialize bounded fixtures. This
test-only oracle is not a production streaming API and provides no:

- filesystem;
- chunking or physical deduplication;
- durable publication;
- retention policy;
- range-read optimization;
- crash recovery;
- corruption repair;
- compaction;
- concurrency or performance claim.

The model computes identity through Keep's public `BlobId` API, while the
checked-in vectors were generated independently with `b3sum`. Agreement is
therefore not a self-authored golden. The repository checker streams each
canonical preimage through the same deadline-bounded external-digest adapter
used by protocol conformance. The deadline clock starts before synchronous
spawn. After spawn returns, its remaining time bounds stdin transfer and output
collection; stdout and stderr have independent byte limits; and timeout or
collection failure kills the complete child process group. Child reaping and
reader retirement use fixed per-step cleanup grace periods and remain typed if
teardown cannot be proved. Digest-specific preimage construction remains owned
by this checker rather than the process adapter.

## Exact M1 acceptance boundary

M1 is complete when:

- ADR-0001 and ADR-0002 are accepted;
- the checked-in corpus passes its independent checker;
- public `BlobId` calculation matches every vector under every required
  partition plan;
- canonical text and binary codecs refuse the original identity or decode to a
  distinct supported identity exactly as each named mutation declares;
- the bounded reference model executes `steps.tsv` exactly;
- tests prove nearby state preservation, side-effect-free substitution refusal,
  and distinct absence/mismatch outcomes;
- debug, release, doctest, lint, fuzz-target compilation, dependency, and audit
  gates are green.

M1 does not establish chunk reuse, production ingest, exact range I/O,
durability, restart recovery, physical corruption refusal, retention,
compaction, encryption, Echo agreement, or Graft integration. Those assertions
remain `declared-future` until their owning milestones provide public-path
evidence.

# Hold an adapter to the read laws

This page is for the author of a `ContentReads` implementation outside the
`keep` crate. It shows how to run the published read laws against your
adapter, what each law requires, how a failure is reported, and what a pass
does not show.

The laws are the module `keep::conformance::read_laws`. It exists only when
the `adapter-conformance` feature is on. The feature adds the `conformance`
namespace and changes nothing else: identity, encoding, verification and durability
behave the same with it on or off.

## Run the laws

Turn the feature on for your test builds. This manifest line is
illustrative: `keep` is not published to a registry, so name it by path or
by Git revision.

```toml
[dev-dependencies]
keep = { path = "../keep", features = ["adapter-conformance"] }
```

Then write three things in a test: a refusal oracle, a fixture, and the
three calls. The example is the doctest of `src/store/read_laws/mod.rs`,
which `cargo test --all-features` runs; the law
`the_page_example_is_the_doctest_source` fails when this copy differs from
it. It holds the reference store to the laws; put your adapter in its place.

```rust
use std::io::Cursor;

use keep::conformance::read_laws::{
    RefusalOracle, absence_refuses, ranges_exactly, reconstructs_exactly,
};
use keep::{
    BlobId, ByteLength, ByteOffset, ByteRange, ContentStaging, LayoutEntryLimit,
    RangePlanError, RangeReadError, ReconstructionError, ReferenceStore,
    ReferenceStoreCapacity, StagedContent, StagingLimits,
};

// How this adapter names the two refusals the laws require.
const ORACLE: RefusalOracle<ReferenceStore> = RefusalOracle {
    past_end: |refusal| {
        matches!(
            refusal,
            RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })
        )
    },
    absent: |refusal| matches!(refusal, ReconstructionError::BlobMissing { .. }),
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The fixture: content the caller knows, stored in the adapter.
    let content = b"bytes the fixture chose";
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1024));
    let staged = ContentStaging::stage(
        &mut store,
        &mut Cursor::new(content),
        StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
    )?;
    let receipt = StagedContent::commit(staged)?;
    let (target, layout_id) = (receipt.target(), receipt.layout_id());

    reconstructs_exactly(&store, target, layout_id, content)?;
    let ranges = [
        ByteRange::new(ByteOffset::new(0), ByteLength::new(5))?,
        ByteRange::new(ByteOffset::new(23), ByteLength::new(0))?,
    ];
    ranges_exactly(&store, &ORACLE, target, content, &ranges)?;
    absence_refuses(&store, &ORACLE, BlobId::hash_bytes(b"never stored")?)?;
    Ok(())
}
```

The adapter passed when all three calls returned `Ok(())`, so the test
passes. Each law returns `Ok(())` or a `ReadLawViolation`. A violation implements
`std::error::Error`, so `?` in a test that returns
`Result<(), Box<dyn Error>>` reports it. That needs the adapter type to be
`'static`, because the violation is generic over the adapter.

### The fixture

You supply every value; no law needs a value that only Keep can build.

- `target` and `expected`: a blob your adapter holds, and its complete
  bytes. Get the identity from `BlobId::hash_bytes` or from the receipt
  your writer returned.
- `layout_id`: the layout your adapter's `reconstruct` selects for
  `target`. With one committed layout per blob, it is that layout.
- `ranges`: at least one `ByteRange` inside `expected`. Include a range
  that crosses a chunk boundary, an empty range, and the empty range at the
  end of the content.
- `absent`: an identity your adapter does not hold, for example the hash of
  bytes you never stored.

Use content of more than one chunk, and repeat the laws for the empty blob.
A law judges only the fixtures it is given.

### The refusal oracle

Your adapter keeps its own error types, so only you can say which value is
"the range ends past the blob" and which is "the blob is absent".
`RefusalOracle` holds one function pointer for each. Match the exact
variant: an oracle that returns `true` for every error weakens the two
refusal requirements to "some error was returned".

## What each law requires

The requirements are checked in the order listed, and the first one that
does not hold is reported.

### `reconstructs_exactly`

1. `contains_blob(target)` answers `true`.
2. `reconstruct(target)` returns a receipt and emits exactly `expected`.
3. `reconstruct_layout(layout_id)` returns a receipt and emits exactly
   `expected`.
4. The two receipts are equal.

### `ranges_exactly`

1. For each range, in order: `read_range(target, range)` returns a receipt
   and emits exactly that slice of `expected`.
2. `read_range` for the one-byte range that starts at the end of the
   content returns an error.
3. `past_end` recognises that error.
4. Nothing was written to the output of that refused read.

### `absence_refuses`

1. `contains_blob(absent)` answers `false`.
2. `reconstruct(absent)` returns an error.
3. `absent` recognises that error.
4. Nothing was written to the output.

## Read a violation

`ReadLawViolation::law()` names the broken law as a `ReadLaw`.
`observation()` returns a `ReadLawObservation` whose variant says which
requirement failed and carries the observed state:

| Variant | Expected | Carries |
| --- | --- | --- |
| `MembershipUnanswered` | a membership answer | the blob, your `ContainsError` |
| `MembershipMismatch` | the fixture's answer | the blob, the expected and observed `Membership` |
| `ReconstructionRefused` | a receipt for a present blob | the entry point, your `ReconstructionError` |
| `ReconstructedContentMismatch` | exactly `expected` | the entry point, a `ContentDifference` |
| `ReceiptMismatch` | equal receipts | both of your receipts |
| `RangeRefused` | a receipt for a range inside the blob | the range, your `RangeError` |
| `RangeContentMismatch` | exactly the requested slice | the range, a `ContentDifference` |
| `PastEndRangeServed` | a refusal | the range, your receipt |
| `PastEndRefusalUnrecognized` | the refusal `past_end` recognises | the range, your `RangeError` |
| `AbsentBlobServed` | a refusal | the blob, your receipt |
| `AbsenceRefusalUnrecognized` | the refusal `absent` recognises | the blob, your `ReconstructionError` |
| `RefusalEmittedBytes` | nothing written before a refusal | the `RefusalProbe`, the number of bytes written |
| `FixtureDefect` | a usable fixture | a `ReadLawFixtureDefect` |

Your errors and receipts are carried verbatim as your own types, and
`source()` returns your error when the variant has one. What they hold is
your adapter's choice. The suite itself adds no stored bytes: a
`ContentDifference` holds the expected length, the observed length and the
first differing position, and `RefusalEmittedBytes` holds a count and the
`RefusalProbe` that names the refused read.

The two renderings differ on purpose:

- `Display` (the message) states the expected and the observed state. It
  prints no blob or layout identity, no receipt and no adapter error.
- `Debug` prints every field, including identities and whatever your
  receipts and errors print. The receipts of both adapters in this
  repository print content identities.

`FixtureDefect` means the law could not judge the adapter: `ranges` was
empty, or a range was not inside `expected`. Fix the fixture.

`ReadLawObservation`, each of its variants with fields, `ReadLaw`,
`ReadLawFixtureDefect`, `ReconstructionEntry` and `RefusalProbe` are
`#[non_exhaustive]`, so the read laws can gain variants and fields without
breaking your tests. Match the variants you assert on, end each field
pattern with `..`, and keep a wildcard arm.

A wrong adapter that flips one reconstructed byte prints this message
(observed from `tests/read_law_conformance/violation_report_laws.rs`):

```text
read law reconstructs_exactly of suite version 1 is broken: reconstruct emitted other bytes: expected 64 bytes, observed 64 bytes, first difference at position 3
```

## What a pass shows

A pass shows that the adapter met the requirements above, at suite version
`READ_LAW_SUITE_VERSION` (currently 1), for the fixtures you chose. Record
the version beside any statement that an adapter passed. The version
changes when a law is added, removed, or changed in what it accepts. It is
the version of the read laws alone; each law family under
`keep::conformance` carries its own.

A pass does not show any of these:

- that bytes are authenticated before they are emitted. The laws compare
  output with the expected bytes; they do not corrupt stored data;
- staging and commit behaviour (#272);
- interruption recovery, corruption detection, retention, refusal
  consistency, or durability (#271);
- behaviour for content the fixtures did not include.

Each of the following wrong adapters also passes all three laws at suite
version 1 with the fixture this page recommends. The crate-private laws
this suite replaced did not catch them either. Probes for them are planned
as suite version 2 and are not part of this version.

- A range receipt that lies. `ranges_exactly` requires a receipt and
  discards it.
- Wrong bytes from `read_layout_range`. No law calls it.
- A range that starts inside the blob and ends past its end, served
  truncated. The one past-the-end probe starts at the end. You cannot add
  such a range to `ranges` yourself: the law refuses it as the
  `RangeOutsideContent` fixture defect, so the suite cannot probe it.
- A zero-length range that starts far past the end, served. The fixture
  defect stops that range too.
- A wrong refusal for any range beyond the length other than the one probe,
  the one-byte range at the end.
- `reconstruct_layout` that ignores the layout identity and serves whatever
  it holds. The fixture asks only for a layout the adapter has.
- `read_range` for an absent blob, served. Absence is checked through
  `contains_blob` and `reconstruct` only.
- Every identity except the one `absent` probe reported present and served.
- Two reconstruction receipts that are equal and both wrong. The law
  compares them with each other, not with an expected receipt.

No registry, badge or signed attestation of conformance exists.

## Costs

The laws materialize what the adapter emits: `reconstructs_exactly` holds
two complete reconstructions in memory in turn, and `ranges_exactly` holds
each emitted range. A faulty adapter that writes without bound makes the
law allocate without bound. Size the fixtures for a test, not for a
production blob.

## Evidence in this repository

`tests/read_law_conformance.rs` calls only `keep::` public items; one law in it also reads this crate's doctest source as text, to hold the example above equal to it. Cargo
builds it only with the `adapter-conformance` feature and otherwise skips
it. It runs
the laws against the `ReferenceStore`, against a `DurableSnapshot` on Linux
and macOS, and against an adapter the test defines with its own receipt and
error types. That adapter passes when honest. Made wrong in one way at a
time, and given two unusable fixtures, it produces every variant in the
table above. One fixture defect has no law: `PastEndProbeUnrepresentable`
needs content of `u64::MAX` bytes.

Both store adapters in this repository were written by the authors of the
suite. The suite has not yet been run by an adapter author outside it.

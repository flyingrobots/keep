# Where canonical layout identity is derived

Status: investigation for
[#275](https://github.com/flyingrobots/keep/issues/275), dated 2026-12-05.
Every `path:line` below is at commit
`3a9e1b873f09ca08b76b93e68c779fa4d8c7d2f8` on `main`. This page maps what
exists. It does not choose where the format layer lives (#286), move code
(#287), or settle pull request #253 (#290).

## Update for #445: the staging identity streams

This section supersedes the materialization statements below for the staging path only; the rest of the page stands as written on 2026-12-05.

- **One emitter owns the record's byte order.** `src/adapters/layout_record_emitter.rs` emits the 144-byte header and then each 44-byte entry into a `LayoutRecordSink`. It has two sinks: `Vec<u8>`, used by `encode_layout`, and `LayoutIdentitySink` in `src/adapters/layout_identity_hasher.rs`. All checked conversions (`u32` entry count, record length, checksum-covered length) run once, in `LayoutRecordPlan::of`, before any byte is emitted.
- **The preimages are still defined once.** `layout_record_format.rs` now defines the checksum preimage as `checksum_state` (domain, format version, algorithm) plus `finish_checksum` (covered length), and the identity preimage as `layout_id_state` (domain, version, codec) plus `finish_layout_id` (record length). `record_checksum` and `calculate_layout_id` are those prefix, one `update` over the bytes, and that suffix, so the encoder and the decoder hash exactly what they hashed before.
- **Streaming identity.** `layout_id_of` feeds each emitted piece to the checksum state and the identity state together. When the body ends it finishes the checksum, feeds its 32 bytes to the identity state, checks the emitted count against the plan (`LayoutEncodeError::InvariantLength` otherwise) and finishes the identity. BLAKE3's incremental update hashes the concatenation of its inputs, so the digest equals hashing the materialized record. It allocates nothing: two BLAKE3 states on the stack. `AdmittedLayout::canonical_layout_id` is the crate-private operation that calls it.
- **Callers.** `ReferenceStore::stage_bounded` (and so `stage` and `stage_expected`) uses `canonical_layout_id`. The other identity-only callers listed under [Calls that encode only to obtain an identity](#calls-that-encode-only-to-obtain-an-identity) still call `encode_record().id()`; moving them is outside #445. `encode_record` is unchanged for every caller that needs the bytes.
- **Evidence.** `src/adapters/layout_identity_hasher_tests.rs`: the differential law against `encode_record().id()` over specified edge counts and 64 fixed-seed generated layouts, the zero-allocation law at 1,048,576 entries, and a calibration law that a reversed-entry stream names a different identity. The golden layout fixtures (`tests/layout_record.rs`, the Worldline durable layout laws) pass unchanged. Unclear item 5 is answered for this path in the direction ADR-0013 recorded: materialization is a property of the encoder, not of the derivation.

## Answer

- **One production implementation exists: yes, exactly one.**
  `calculate_layout_id` at `src/adapters/layout_record_format.rs:42` is the
  only function in `src`, `xtask/src`, `benchmark`, `benches` and `fuzz` that
  hashes the `LayoutId` preimage. It has two callers, the encoder and the
  decoder's expected-identity check.
- **One independent re-implementation exists, as a test oracle:**
  `verify_layout_id` at `tests/layout_oracle/support.rs:123`.
- **Nothing outside `src/adapters` can call the derivation directly.**
  `calculate_layout_id` is `pub(super)`. A caller that holds an
  `AdmittedLayout` and needs its `LayoutId` calls
  `AdmittedLayout::encode_record`, which builds the complete record in memory,
  and then discards the bytes. All five non-test calls of `encode_record` in
  `src` do this, and `src` has no call that keeps the bytes.
- **The identity covers the whole canonical record, checksum included.**
  Deriving it therefore needs every header constant, the entry emission, the
  checksum and `BlobId::encode_binary`, not only the 9-line hash function.
- **Five questions stay open** and are listed under
  [Unclear items](#unclear-items): the decoder, one version constant used for
  two meanings, the returned record type, the coordinate codecs, and
  whole-record materialization.

## The ownership table this page classifies against

The ruling of 2026-12-05 ("The LayoutId ruling") makes the identity preimage
and the derivation algorithm domain law, with one authoritative
implementation in a shared, pure format layer beneath the core.

| Concern | Ownership |
| --- | --- |
| What constitutes a valid layout | Core |
| What constitutes layout identity | Core |
| Canonical identity-bearing bytes | Domain format |
| Hash derivation | Domain format |
| Reading bytes from disk | Adapter |
| Maintaining records in memory | Adapter |
| Storage-specific encoding and framing | Adapter |

The row assignments in this page are this investigation's reading of that
table. They are inferences, not rulings.

## The derivation

The [flat chunk layout specification](../formats/flat-chunk-layout-v1/README.md)
defines the preimage at lines 48 to 69: BLAKE3-256 over the domain
`KEEP:LAYOUT:ID\0\0`, the identity-envelope version, the layout codec, the
complete canonical record `P` including its 32-byte checksum, and the length
of `P`. The envelope is the one accepted by
[ADR-0002](../adr/0002-separate-identity-from-physical-storage.md).

`calculate_layout_id` (`src/adapters/layout_record_format.rs:42-50`) hashes
exactly those five inputs and returns
`LayoutId::from_validated_parts(record_length, digest)`.

### Functions that compute a `LayoutId` from bytes

```bash
git grep -n 'calculate_layout_id'
```

| Site | Role |
| --- | --- |
| `src/adapters/layout_record_format.rs:42` | Definition, `pub(super)` |
| `src/adapters/layout_record_encoder.rs:45` | Caller: `encode_layout` derives the identity of the record it emitted |
| `src/adapters/layout_record_decoder.rs:160` | Caller: `verify_expected_identity` derives the identity of the input and compares it with `LayoutDecodePolicy::expected_id` |

The decoder derives an identity only when the policy carries an expected
one (`src/adapters/layout_record_decoder.rs:157-159`). `decode_record`
returns an `AdmittedLayout` and never returns a `LayoutId`.

Evidence that no second production implementation exists:

```bash
git grep -n 'KEEP:LAYOUT:ID' -- '*.rs'
git grep -n -i '4b4545503a4c41594f55543a4944' -- '*.rs'
git grep -n 'blake3::\|framed_blake3::' -- src
```

The domain bytes appear in two production files:
`src/adapters/layout_record_format.rs:20`, which feeds the hasher, and
`src/adapters/layout_id_binary.rs:6`, which is the magic of the binary
coordinate and feeds no hasher (its uses are lines 21, 22 and 46, and
`src/adapters/retention/root_anchor_prefix.rs:13`). `xtask/src`, `benchmark`,
`benches` and `fuzz` contain no match. Two tests hold a literal copy of the
bytes to build a wrong coordinate magic and hash nothing:
`src/adapters/retention/filesystem_retention_body_prefix_tests.rs:136` and
`tests/segment_record_header/identity_laws.rs:61`.

### Constructions that do not compute

`LayoutId` has private fields (`src/layout/id.rs:12-15`), so every
construction goes through `LayoutId::from_validated_parts`
(`src/layout/id.rs:18`, `pub(crate)`).

```bash
git grep -n 'LayoutId::from_validated_parts'
git grep -n 'Self::from_validated_parts' -- src/layout/id.rs src/adapters/layout_id_binary.rs
```

| Site | What it trusts |
| --- | --- |
| `src/adapters/layout_record_format.rs:49` | The derivation above |
| `src/adapters/layout_id_binary.rs:63` | `LayoutId::parse_binary`: a 60-byte binary coordinate, checked for width, magic, version, codec and plan length |
| `src/adapters/layout_id_text.rs:60` | `FromStr for LayoutId`: a text coordinate, checked for its fixed fields, plan length and digest |

Parsing proves coordinate shape only, as `src/layout/id.rs:9-10` states.
Production callers of the binary parser:

```bash
git grep -n 'LayoutId::parse_binary\|parse::<LayoutId>' -- '*.rs'
```

| Site | Storage record that embeds the coordinate |
| --- | --- |
| `src/adapters/segment_record_identity_admission.rs:75` | Segment record header |
| `src/adapters/catalog_entry_decoder.rs:113` | Catalog entry |
| `src/adapters/retention/root_anchor_decoder.rs:69` | Retention root anchor |

No production code calls the text parser. Its test callers are
`tests/catalog_model/record_inputs.rs:39`, `tests/layout_decode.rs:17`,
`tests/layout_id.rs:22` and `:45`, and `tests/layout_mutations.rs:71`. Test
callers of the binary parser are `tests/layout_id.rs:23`, `:59` and `:62`,
`tests/layout_mutations.rs:92`, `tests/layout_oracle/support.rs:143` and
`tests/segment_record_header.rs:46`.

### Where an identity is verified

Verification is always the decoder with an expected identity.

```bash
git grep -n 'with_expected_id' -- '*.rs'
```

| Site | What is checked |
| --- | --- |
| `src/adapters/segment_record_admission.rs:18` | A layout record's payload against the identity in its segment record header |
| `src/adapters/blob_verification.rs:76` | The same, while `CatalogSnapshot::verify_blob` searches for a layout |
| `src/adapters/durable/snapshot.rs:241` | A catalogued record against the requested `LayoutId` on a durable read |
| `src/adapters/retention/closure_verifier.rs:74` | A catalogued record against a retention anchor's `LayoutId` |

Test and fuzz callers: `fuzz/fuzz_targets/layout_record.rs:21`,
`tests/layout_decode.rs:19`, `tests/layout_mutations.rs:76` and `:96`,
`tests/layout_properties.rs:43`.

### Where an identity is assumed

These sites accept a `LayoutId` beside an `AdmittedLayout` and do not check
that the two correspond:

- `reconstruct_admitted` (`src/authenticated_read/reconstruction.rs:12`),
  `read_admitted` (`src/authenticated_read/range_read_execution.rs:14`) and
  `ChunkReader::new` (`src/authenticated_read/chunk_reader.rs:26`) take both
  as parameters and use the identity in receipts and refusals.
- The reference store keeps `BTreeMap<LayoutId, AdmittedLayout>`
  (`src/reference/store.rs:44`). The key is the identity derived once at
  staging (`src/reference/ingestion.rs:111-116`) and is not derived again on
  a read.
- `segment_record_admission::from_layout`
  (`src/adapters/segment_record_admission.rs:36-42`) writes
  `CanonicalLayoutRecord::id` into a segment record header without
  recomputing it. `CanonicalLayoutRecord` can only be built by the encoder
  (`from_parts` is `pub(super)`, `src/adapters/layout_record.rs:20`).

## Calls that encode a record

```bash
git grep -n 'encode_record' -- '*.rs'
```

The command returns 41 lines: the definition at
`src/adapters/layout_record.rs:66` and 40 calls. No call is in `benchmark` or
`benches`.

### Calls that encode only to obtain an identity

Each of these keeps `.id()` and drops the record bytes.

| Site | Caller | Layer at this commit |
| --- | --- | --- |
| `src/reference/ingestion.rs:112` | `ReferenceStore::stage`, for `StagedBlob` | Reference store |
| `src/reference/range_read.rs:125` | `ReferenceStore::read_admitted_layout_range` | Reference store |
| `src/reference/reconstruction.rs:92` | `ReferenceStore::reconstruct_admitted_layout` | Reference store |
| `src/adapters/durable/layout_reads.rs:34` | `reconstruct_admitted_layout` on a durable snapshot | Durable adapter |
| `src/adapters/durable/layout_reads.rs:94` | `read_admitted_layout_range` on a durable snapshot | Durable adapter |
| `src/authenticated_read/chunk_reader.rs:206` | Test module of a core module | Core, `cfg(test)` |
| `src/authenticated_read/chunk_reader.rs:233` | Test module of a core module | Core, `cfg(test)` |
| `tests/blob_verification/root_laws.rs:62` | Integration test | Test |
| `tests/blob_verification/root_laws.rs:120` | Integration test (`.id()` at line 129) | Test |
| `tests/golden_file_worldline/durable_layout_laws.rs:66` | Integration test | Test |
| `tests/retained_catalog_publication/catalog_fixture.rs:97` | Integration test | Test |

The four record entry points decode and then re-encode for the same reason:
`read_record_range` and `reconstruct_record` in `src/reference/range_read.rs:145-158`,
`src/reference/reconstruction.rs:111-123` and
`src/adapters/durable/layout_reads.rs:57-70` and `:112-126` call
`decode_record` and pass the layout to the admitted-layout method above. The
caller's bytes are decoded, encoded again, and hashed.

The two `chunk_reader.rs` calls sit in a module governed as core, and they
reach an adapter-defined method without naming an adapter-owned item:
`encode_record` is an inherent method on the core type `AdmittedLayout`.

### Calls that use the record bytes

These are not identity-only and are listed so the count closes.

- `xtask/src/durability_crash_matrix/production_protocol/crash_blob.rs:63`
  keeps the record, writes its bytes at line 93 and uses its identity at
  line 104. The first reading recorded on #275 listed this call as
  identity-only; it is not.
- `fuzz/fuzz_targets/layout_record.rs:11` compares bytes and then uses the
  identity.
- In `tests/`: `blob_verification.rs:24` and `:69`,
  `blob_verification/profile_law.rs:25`,
  `blob_verification/refusal_laws.rs:22` and `:89`,
  `blob_verification/root_laws.rs:18` and `:89`,
  `catalog_model/record_inputs.rs:92`, `catalog_verification.rs:103`,
  `golden_file_worldline/durable_layout_laws.rs:102`, `layout_decode.rs:22`,
  `layout_mutations.rs:29`, `layout_oracle.rs:31`,
  `layout_properties.rs:41` and `:45`, `layout_record.rs:37`,
  `range_read.rs:124`, `range_read_entrypoints.rs:23` and `:62`,
  `retained_catalog_publication/catalog_fixture.rs:117`,
  `retention_closure/adversarial_catalog_laws.rs:89`,
  `retention_closure/repeated_chunk_law.rs:31`, `segment_record.rs:57`,
  `segment_verification/record_laws.rs:120`, `segment_writer.rs:92`,
  `streaming_cas/refusal_laws.rs:20` and `support/populated_store.rs:116`.

## Independent re-implementations and frozen values

```bash
git grep -n 'KEEP:LAYOUT:ID\|KEEP:LAYOUT:SUM\|KEEP:LAYOUT:PLAN' -- '*.rs'
git grep -n 'keep:layout:v1' -- '*.rs'
git grep -l -i '4b4545503a4c41594f55543a4944' -- conformance xtask/tests
```

| Site | What it is |
| --- | --- |
| `tests/layout_oracle/support.rs:123-148` | `verify_layout_id`: the only independent derivation. It hashes the preimage with literal constants, assembles the 60-byte coordinate by hand and compares it with `layouts.tsv`. It uses the production `LayoutId::parse_binary` and `Display` only to compare the text form (line 143). |
| `tests/layout_oracle/support.rs:103-121` | `verify_checksum`: an independent record checksum |
| `tests/layout_oracle/support.rs:24-46` | `verify_record`: field-by-field record check at literal offsets. It uses the production `BlobId` text parser and `encode_binary` for the target field (line 49). |
| `tests/layout_mutations/support.rs:13` | An independent checksum domain for recomputing a checksum after a mutation. It derives no identity. |
| `conformance/layout/v1/layouts.tsv` | Four frozen cases. Column `layout_id` is the text coordinate and `layout_id_binary_hex` the binary one. The [corpus origin](../../conformance/layout/v1/ORIGIN.md) records that `b3sum` 1.8.5 produced them before a production encoder existed. |
| `conformance/layout/v1/invalid-layout-id-binary.tsv`, `invalid-layout-id-text.tsv` | Refusal vectors for the two coordinate parsers |
| `conformance/segment-store/v1/one-zero-bundle-segment.hex`, `one-zero-bundle-catalog.hex`, `conformance/segment-store/v2/one-anchor-root.hex` | Storage fixtures that embed the `one-zero` binary coordinate |
| `xtask/tests/segment_store_protocol_contract/fixture_oracle/bundle_encoding.rs:5-8` | A literal copy of the `one-zero` binary coordinate |
| `xtask/tests/retention_store_v2_format_oracle/artifacts/retention.rs:11` | A literal 60-byte `LAYOUT_ID`, compared with `layouts.tsv` at `fixture_assertion.rs:107-111` |
| `tests/catalog_model/record_inputs.rs:30` and `:34`, `tests/retention_closure.rs:39`, `tests/retention_root_encoding.rs:24`, `tests/retention_values.rs:13` | Literal text coordinates |

Tests that hold the production derivation to the frozen values:
`tests/layout_record.rs:41` (encoder identity against `layouts.tsv`),
`tests/layout_decode.rs:17-25` (decoder with the frozen identity as the
expected one, then re-encode) and `tests/layout_oracle.rs:21-31` (oracle
first, then encoder bytes).

`xtask/src` holds no layout identity oracle. `B3sumOracle`
(`xtask/src/golden_file_worldline/b3sum_oracle.rs:14`) hashes the `BlobId`
preimage `KEEP:BLOB:DATA`, not the layout one.
`xtask/src/fuzz_seed_corpus/layout_seeds.rs:9-15` copies the four record
fixtures as fuzz seeds and derives nothing.

## What the derivation depends on

`encode_layout` (`src/adapters/layout_record_encoder.rs:12-47`) is the only
path from an `AdmittedLayout` to a `LayoutId`. This table assigns each thing
that path uses to one row of the ownership table. "Shared" names the other
production users.

| Item | Site | Row | Shared with |
| --- | --- | --- | --- |
| `calculate_layout_id` | `layout_record_format.rs:42-50` | Hash derivation | Decoder (`layout_record_decoder.rs:160`) |
| `LAYOUT_ID_DOMAIN` | `layout_record_format.rs:20` | Hash derivation | The same 16 bytes are `BINARY_MAGIC` in `layout_id_binary.rs:6` |
| `LAYOUT_CODEC` | `layout_record_format.rs:7` | Hash derivation; the encoder also emits it in the header (`layout_record_encoder.rs:57`) | Header decoder; a second constant of the same name and value is at `layout_id_binary.rs:8` |
| `FORMAT_VERSION` | `layout_record_format.rs:6` | Unclear, item 2 below | Header decoder, checksum |
| `blake3` crate | `layout_record_format.rs:33`, `:43` | Hash derivation | Chunk and blob hashers in core (`src/chunk/hasher.rs:11`, `src/blob/hasher.rs:21`) |
| `MAGIC`, `FLAGS`, `HEADER_LENGTH`, `ENTRY_LENGTH`, `CHECKSUM_ALGORITHM`, `CHUNK_HASH_ALGORITHM`, `CHUNK_IDENTITY_VERSION` | `layout_record_format.rs:5-15` | Canonical identity-bearing bytes | Header decoder (`layout_header_decoder.rs:4-7`) |
| `PROFILE_IDENTITY_VERSION`, `PROFILE_HASH_ALGORITHM` | `layout_record_format.rs:16-17` | Canonical identity-bearing bytes | Decoder (`layout_record_decoder.rs:83-94`) |
| `RESERVED` | `layout_record_format.rs:18` | Canonical identity-bearing bytes | Encoder only |
| `CHECKSUM_LENGTH`, `record_length` | `layout_record_format.rs:12`, `:22-27` | Canonical identity-bearing bytes | Framing (`layout_record_framing.rs:3`), decoder |
| `CHECKSUM_DOMAIN`, `record_checksum` | `layout_record_format.rs:19`, `:29-40` | Canonical identity-bearing bytes: the checksum is part of the hashed record | Decoder (`layout_record_decoder.rs:67`) |
| `append_header`, `append_entries` | `layout_record_encoder.rs:49-79` | Canonical identity-bearing bytes | None |
| `BlobId::encode_binary` with `BINARY_MAGIC`, `IDENTITY_VERSION`, `HASH_ALGORITHM` | `blob_id_binary.rs:6-8`, `:19-31` | Canonical identity-bearing bytes: 59 bytes at record offset 44 | Retention root encoding (`retention/root_encoder.rs:62`, `:117`, `retention/root_anchor_order_prefix.rs:38`) |
| `AdmittedLayout::target`, `profile`, `entries`; `LayoutEntry::offset`, `chunk_id`; `ChunkId::length`, `digest`; `StorageProfileId::digest` | `src/layout/admitted.rs:60-72` and the types' own modules | What constitutes a valid layout (core) | All readers |
| `LayoutRecordLength`, `LayoutRecordLength::from_wire` | `src/layout/record_length.rs:14`, `:22` | What constitutes layout identity (core): it is a field of `LayoutId` | Framing, both coordinate parsers |
| `LayoutId::from_validated_parts` | `src/layout/id.rs:18` | What constitutes layout identity (core) | Both coordinate parsers |
| Buffer allocation and `verify_emitted_length` | `layout_record_encoder.rs:23-35`, `:81-92` | Unclear, item 5 below | None |
| `CanonicalLayoutRecord` | `layout_record.rs:14-44` | Unclear, item 3 below | Segment record preparation |
| `LayoutEncodeError` | `layout_encode_error.rs:10` | Unclear, item 5 below | Three wrapping error variants |

`ENTRY_WIDTH` (`layout_record_format.rs:11`) is the one constant in that file
the derivation does not use; only the decoder does
(`layout_record_decoder.rs:136`).

Two facts about the core side:

- The core already holds copies of three format widths.
  `src/layout/record_length.rs:5-7` defines `HEADER_AND_CHECKSUM_LENGTH = 176`,
  `ENTRY_LENGTH = 44` and `MAXIMUM_RECORD_LENGTH = 46_137_520`, which restate
  `HEADER_LENGTH + CHECKSUM_LENGTH` and `ENTRY_LENGTH` from
  `layout_record_format.rs:9`, `:10` and `:12`. Nothing ties the two sets
  together in code.
- The derivation materializes the complete record, up to
  `LayoutRecordLength::MAXIMUM` (46,137,520 bytes), because
  `calculate_layout_id` takes one `&[u8]`.

### Unclear items

Each item below could not be assigned to exactly one row.

Assigned after this investigation:
[ADR-0013](../adr/0013-canonical-layout-format-layer.md#the-format-layer-is-a-private-submodule-of-the-core-layout-module)
assigns all five. The items below stand as written on 2026-12-05.

1. **The decoder.** `layout_header_decoder.rs`, `layout_record_framing.rs`,
   `layout_record_decoder.rs` and `layout_decode_error.rs` with its display
   module read canonical bytes back into an `AdmittedLayout`. They do no I/O,
   so "Reading bytes from disk" does not describe them, and they parse the
   identity-bearing bytes, not a storage-specific frame. They share every
   constant in `layout_record_format.rs` with the encoder except two:
   `RESERVED` is encoder-only and `ENTRY_WIDTH` is decoder-only. They contain the only identity verification in production. Question:
   is admitting canonical record bytes part of the domain format, or is it
   the "entire codec" the ruling says not to move inward?
2. **`FORMAT_VERSION` as the envelope version.** The specification calls the
   first hashed integer the "layout identity-envelope version" (README line
   63). `calculate_layout_id` passes `FORMAT_VERSION`, the record format
   version, at `layout_record_format.rs:45`. The binary coordinate has its
   own `IDENTITY_VERSION` at `layout_id_binary.rs:7`. All three are `1`.
   Question: is the envelope version one constant shared with the coordinate
   codec, or the record format version?
3. **`CanonicalLayoutRecord`.** It owns the emitted bytes and their identity.
   The five production identity-only callers want only the identity; segment
   record preparation wants both. Question: does the single implementation
   return the record, or only the identity?
4. **The coordinate codecs.** `layout_id_binary.rs`, `layout_id_text.rs` and
   `blob_id_binary.rs` define how an identity is written, not how it is
   derived. The layout specification defines both `LayoutId` forms (README
   lines 71 to 110), and the binary forms are embedded in segment, catalog
   and retention records. `BlobId::encode_binary` is identity-bearing for
   layouts, but its `parse_binary` half is used only by decoders. Question:
   do the coordinate codecs travel with the derivation, and if only
   `BlobId::encode_binary` does, where does `parse_binary` stay?
5. **Whole-record materialization and its failure type.** The derivation
   allocates the complete record before hashing
   (`layout_record_encoder.rs:23-35`) and reports failure as
   `LayoutEncodeError`. Question: is building the whole record part of the
   derivation's contract, which makes allocation failure a domain-format
   error, or a property of this encoder?

## What the single implementation would exclude

Under the ruling's three adapter rows, these files stay adapter-owned:

- **Reading bytes from disk.** `src/adapters/segment_reader.rs`,
  `segment_record_decoder.rs`, `catalog_snapshot.rs`,
  `filesystem_catalog_snapshot.rs`, `durable/snapshot.rs` and
  `durable/layout_reads.rs`. `durable/snapshot.rs:230-244` finds the record
  payload in a catalog and hands it to the decoder.
- **Maintaining records in memory.** `src/reference/store.rs` (the two maps
  at lines 44 and 45), `staged_blob.rs`, `published_blob.rs` and
  `ingestion.rs`.
- **Storage-specific encoding and framing.** `segment_record_header.rs`,
  `segment_record_identity_encoding.rs`,
  `segment_record_identity_admission.rs`, `segment_record_admission.rs`,
  `admitted_segment_record.rs`, `catalog_entry_decoder.rs`,
  `retention/root_encoder.rs`, `retention/root_anchor_decoder.rs` and
  `retention/root_anchor_prefix.rs`. Each embeds or checks a `LayoutId`
  coordinate inside a storage record and derives nothing.

The decoder files and the coordinate codecs are not in this list because
their row is unclear (items 1 and 4 above).

## `LayoutDecodePolicy` and `LayoutEncodeError`

Pull request #253 moves these two types from `src/adapters` to `src/layout`.

### `LayoutDecodePolicy`

Defined at `src/adapters/layout_decode_policy.rs:12`. It holds two core
values and nothing else: a `LayoutEntryLimit`, which bounds the decoder's
only input-proportional allocation, and an optional expected `LayoutId`. It
names no wire field, storage location or adapter type.

```bash
git grep -n 'LayoutDecodePolicy' -- src xtask/src benchmark benches fuzz
```

| Use | Sites |
| --- | --- |
| Consumed by the decoder | `layout_record_decoder.rs:16`, `:155`, `:188`; `layout_record_framing.rs:18`, `:61` |
| Built inside adapters, always with an expected identity | `segment_record_admission.rs:18`, `blob_verification.rs:76`, `durable/snapshot.rs:240`, `retention/closure_verifier.rs:74` |
| Accepted from the caller and passed to `decode_record` | `src/reference/range_read.rs:148`, `src/reference/reconstruction.rs:114`, `src/adapters/durable/layout_reads.rs:60`, `:115` |
| Fuzz target | `fuzz/fuzz_targets/layout_record.rs:9` |

No module under `src/store`, `src/pipeline`, `src/authenticated_read`,
`src/layout`, `src/retention` or `src/verification` names it. Inside the crate, the only
importers outside `src/adapters` are the two reference-store files, which the
import-direction law lists as exceptions
(`xtask/src/source_structure/import_direction/import_exception.rs:38`, `:41`).
The type is also public API: `src/lib.rs:110` re-exports it at the crate
root, and callers outside the crate pass it to the public `decode_record`
and to the four record entry points above.

Interpretation: it is a caller's bound and expectation for one decode
operation. No production code uses it except to reach the decoder, so this
investigation reads its row as following unclear item 1.

### `LayoutEncodeError`

Defined at `src/adapters/layout_encode_error.rs:10`, with five variants:
`EntryCountOutOfRange`, `RecordLengthOutOfRange`, `HostLengthOutOfRange`,
`Allocation` and `InvariantLength`.

```bash
git grep -n 'LayoutEncodeError\|LayoutEncoding' -- '*.rs'
```

| Use | Sites |
| --- | --- |
| Produced | `layout_record_encoder.rs:16`, `:22`, `:24`, `:32`, `:41`, `:88` only |
| Wrapped | `IngestionError::LayoutEncoding` (`src/reference/ingestion_error.rs:113`), `RangeReadError::LayoutEncoding` (`src/adapters/authenticated_read/range_read_error.rs:27`), `ReconstructionError::LayoutEncoding` (`src/adapters/authenticated_read/reconstruction_error.rs:27`) |
| Wrapping variant constructed | `src/reference/ingestion.rs:113`, `range_read.rs:126`, `reconstruction.rs:93`, `src/adapters/durable/layout_reads.rs:36`, `:96` |

The five construction sites are exactly the five identity-only calls in
`src`. Inside `src`, every wrapped `LayoutEncodeError` therefore comes from
deriving an identity, not from writing a record.

That does not hold for the public API. `AdmittedLayout::encode_record` is
`pub` (`src/adapters/layout_record.rs:66`) and `LayoutEncodeError` is
re-exported at the crate root (`src/lib.rs:110`), so a library consumer who
encodes a record to write it receives the error directly.
`AdmittedSegmentRecord::for_layout`
(`src/adapters/admitted_segment_record.rs:42`) is the `pub` path that takes
such a record, and it has no caller in `src`;
`xtask/src/durability_crash_matrix/production_protocol/crash_blob.rs:63`
and `:93` use both.

Inside the crate, the only importer outside `src/adapters` is
`src/reference/ingestion_error.rs`, an import exception at
`import_exception.rs:33`. The error also crosses the content-store port
without being named there: `src/reference/port.rs:34` and `:35` bind the
port's `ReconstructionError` and `RangeError` to `ReconstructionError` and
`RangeReadError`, which carry it in their `LayoutEncoding` variants.

Interpretation: it is the failure type of the canonical encoder, which is
also the one path from an `AdmittedLayout` to a `LayoutId`. By their own
documentation (`src/adapters/layout_encode_error.rs:11-43`) its variants
fall into three classes, and none describes an invalid layout:

- wire-format bound: `EntryCountOutOfRange` and `RecordLengthOutOfRange`;
- host width and allocation: `HostLengthOutOfRange` and `Allocation`;
- emission invariant: `InvariantLength`.

Inference, not measured: for an admitted layout on a 32-bit or 64-bit host,
only `Allocation` looks reachable. Both `AdmittedLayout` constructors check
the entry count against a `LayoutEntryLimit` of at most 1,048,576
(`src/layout/admitted.rs:34`, `src/layout/decoded_admission.rs:19`,
`src/layout/entry_limit.rs:6`), which bounds the record at
`LayoutRecordLength::MAXIMUM`. No test was written to confirm this.

## Adapter-side `impl` blocks on core types

The proposed record for #251 counted "at least four inherent `impl` blocks
(six methods) and six `Display` or `FromStr` impls" from text searches. A
search over every `impl` in `src/adapters` confirms that count exactly, in
10 lines:

```bash
git grep -nE '^[[:space:]]*impl(<[^>]*>)?[[:space:]]+(.*[[:space:]]for[[:space:]]+)?(crate::)?(LayoutId|AdmittedLayout|BlobId|StorageProfileId)([[:space:]]|\{|$)' -- src/adapters
```

| Site | Block | Public items |
| --- | --- | --- |
| `src/adapters/layout_id_binary.rs:11` | `impl LayoutId` | `BINARY_LENGTH`, `encode_binary`, `parse_binary` |
| `src/adapters/blob_id_binary.rs:11` | `impl BlobId` | `BINARY_LENGTH`, `encode_binary`, `parse_binary` |
| `src/adapters/layout_record.rs:56` | `impl AdmittedLayout` | `encode_record` |
| `src/adapters/layout_record_decoder.rs:172` | `impl AdmittedLayout` | `decode_record` |
| `src/adapters/layout_id_text.rs:17`, `:31` | `Display` and `FromStr` for `LayoutId` | |
| `src/adapters/blob_id_text.rs:16`, `:30` | `Display` and `FromStr` for `BlobId` | |
| `src/adapters/storage_profile_id_text.rs:19`, `:29` | `Display` and `FromStr` for `StorageProfileId` | |

That is four inherent blocks with six methods and two associated constants,
and six trait impls. `StorageProfileId` has no adapter-side inherent block.
The types are defined at `src/layout/id.rs:12`, `src/layout/admitted.rs:12`,
`src/blob/id.rs:33` and `src/profile/id.rs:11`.

A wider pass compared the self type of every non-test `impl` in
`src/adapters` with the types declared there:

```bash
git grep -hoE '^[[:space:]]*(pub(\([a-z:() ]+\))? )?(struct|enum|trait|type) [A-Za-z0-9_]+' -- src/adapters \
  | awk '{print $NF}' | sort -u > adapter-types.txt
git grep -nE '^[[:space:]]*impl(<[^>]*>)? ' -- src/adapters \
  | grep -v '_tests\|/tests/' \
  | sed -E 's/^([^:]+:[0-9]+):[[:space:]]*impl(<[^>]*>)? (.* for )?(crate::)?([A-Za-z0-9_]+).*/\1 \5/' \
  | awk 'BEGIN { while ((getline line < "adapter-types.txt") > 0) own[line] = 1 } !($2 in own)'
```

The command writes `adapter-types.txt` in the current directory. It prints
13 lines: the 10 above and three others. Those are a `From` impl between two
adapter error types whose header spans lines, a `From` impl of an adapter
error for `std::io::Error`, and one macro body that defines an adapter type
(`src/adapters/gc/evidence_digests.rs:16`). It found no adapter-side `impl`
on any other core type.

## Findings and their cards

Each finding names the card that owns it.

| Finding | Card |
| --- | --- |
| One production derivation, two callers, `pub(super)` | #287 |
| Five production calls encode a record only to obtain an identity, plus two in a core test module | #287 |
| The four record entry points decode, re-encode and hash the caller's bytes | #287 |
| The derivation needs the whole encoder and `BlobId::encode_binary` | #286 |
| Unclear item 1: the decoder's row | #286 |
| Unclear item 2: `FORMAT_VERSION` hashed as the envelope version (see [the finding](layout-identity-preimage-version.md)) | #300 |
| Unclear item 3: whether the implementation returns the record | #286 |
| Unclear item 4: the coordinate codecs' row | #286 |
| Unclear item 5: whole-record materialization and its failure type | #286, #290 |
| Core restates three format widths with no link in code | #301 |
| `LayoutDecodePolicy` holds only core values, and production code uses it only to reach the decoder | #290 |
| Inside `src`, every wrapped `LayoutEncodeError` comes from identity derivation; through the public API a consumer who writes a record receives it directly | #290 |
| Four inherent blocks and six trait impls on core types live in `src/adapters` | #291, #280 |
| One independent oracle and four frozen cases exist to hold adapters to | #276 |
| The crash-matrix call is not identity-only | Correction to the first reading on #275 |

## Limits

- The searches are text searches at one commit. A derivation built without
  the literal domain bytes, or an `impl` produced by a macro or split across
  lines, would not match. The BLAKE3 call sites in `src` were listed, and
  only the two in `layout_record_format.rs` sit beside the layout domains;
  the others were not read line by line.
- Calls of `str::parse` with an inferred `LayoutId` target, such as
  `tests/segment_verification/record_laws.rs:123`, do not match the parser
  search. Production code has no text-parser caller under either spelling of
  the search.
- `ChunkId` and `BlobId` derivation are out of scope except where the layout
  preimage consumes them.
- Pull request #253 was read as a file list, not as a diff.
- No code was built or run. Nothing here is a test result.

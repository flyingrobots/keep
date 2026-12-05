# Duplicate records before an incomplete segment tail

<!-- markdownlint-disable MD013 -->

Change kind: bug fix for [#173](https://github.com/flyingrobots/keep/issues/173), under the T-13.2 audit. Owner: `@flyingrobots`. The contract is `KEEP-RECOVERY-010`: duplicate record identities stay a typed refusal, so a segment stage that holds them never becomes a discardable truncation.

## Defect and correction

On unfixed production `982da5633c73b3160cbb40a95c9c0d4570d74817`, `classify_recovery_segment_stage` checked the duplicate-identity index only when a stage ended exactly at a record boundary. A stage with two copies of the one-zero record refused correctly. The same stage followed by one byte of a record header, by a record header and part of its payload, or by the 16-byte seal magic classified as `Truncated`, and `plan_recovery_stage_discard` issued a plan for it.

Every truncation that follows the segment header now passes through `admit_truncated` in `src/adapters/recovery/recovery_segment_classifier.rs`. It runs `segment_identity_index::validate` over the complete records before the boundary and returns `SegmentReadError::DuplicateRecordIdentity` with the identity, both record indexes and both offsets. Tail framing and record decoding are checked first, so their diagnoses are unchanged. The [recovery rationale](../../src/adapters/recovery/rationale.md) records that order.

## RED and GREEN

Test commit `8c08ecf71417b4a45004be68f169a67bf778d1fc` holds the laws without the correction. `cargo test --locked --test recovery_duplicate_tail` compiled and failed eight of thirteen laws at their assertions:

```text
Error: "duplicate records before a partial record header became truncation"
Error: "duplicate records before a partial record payload became truncation"
Error: "duplicate records before a partial seal became truncation"
  left: Planned(Segment(TailHeader { record_index: 2, offset: 354, required: 112, observed: 1 }))
  left: Planned(Segment(Record { record_index: 2, offset: 354, expected: 145, observed: 120 }))
  left: Planned(Segment(Seal { offset: 354, required: 128, observed: 16 }))
assertion `left == right` failed: replay: Case { sequence: [0, 0], tail: RecordPrefix { record: 0, length: 1 } }
  left: Truncated(TailHeader { record_index: 2, offset: 354, required: 112, observed: 1 })
test result: FAILED. 5 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out
```

The output is abridged: each `left` line is the observed value of one failed assertion, whose expected value was the duplicate refusal at indexes 0 and 1, offsets 64 and 209. The five laws that passed are the no-tail control, the fixture-derivation law and the three precedence laws, which pin behaviour the correction preserves.

With the correction at `4b9e8736078df0e94aff2c9a24be5d5345e88107`, the same command reports `13 passed; 0 failed`.

## Laws

All laws are small, in-memory and deterministic, and use only the public API.

- `tests/recovery_duplicate_tail.rs` holds the no-tail control and one classifier law for each tail class. Each asserts the complete refusal: identity, indexes 0 and 1, offsets 64 and 209.
- `tests/recovery_duplicate_tail/planning_laws.rs` fingerprints, admits and assesses the same three stages. Assessment refuses with the same duplicate, so no assessment exists for `plan_recovery_stage_discard` to accept.
- `tests/recovery_duplicate_tail/generated_sweep.rs` enumerates every sequence of zero to three records drawn from the two canonical records of `one-zero-bundle-segment.hex`, followed by no tail, every proper prefix of each record, or every proper prefix of the canonical seal. That is 15 sequences and 635 tails, 9,525 stages. One law checks the classifier and one checks the route through assessment and planning.
- `tests/recovery_duplicate_tail/precedence_laws.rs` holds the three precedence laws: a partial seal with version 2, a tail byte that begins neither magic, and a complete record with a corrupt checksum, each after duplicate records.
- `tests/recovery_duplicate_tail/limit_laws.rs`, added after review, holds two record-limit laws over the partial-seal stage. A limit of one refuses with `RecordCountLimit { maximum: 1, observed: 2 }` before any identity is compared; a limit of two admits both records to the index, which refuses the duplicate. Each was calibrated by one temporary mutation: an identity check over no records, and a limit check loosened by one.

The sweep's oracle is a position model written from the requirement and the version-one layout. It splits the bundle by each record's length field, and it does not call the classifier. A sequence that repeats a record must refuse with the first two positions of that record. Any other sequence must keep its exact `TailHeader`, `Record` or `Seal` truncation, or its reusable state, and only such a truncation may yield a discard plan. The model reads each expected identity through the public `SegmentRecordHeader::decode`, so the identity value is not independent of production header decoding; the positions and offsets are. Each law asserts its witness counts: 6,350 duplicate refusals, 3,170 truncations and 5 reusable prefixes. A failure prints its sequence and tail, which replay it without a seed.

Sequences stop at three records of two kinds, so at most one record repeats and the lawful report is unambiguous. The sweep does not cover two different repeated identities in one stage, records beyond the two canonical ones, or arbitrary bytes.

## Retained counterexamples and the fuzz path

`tests/fixtures/recovery/` holds the three demonstrated stages as hexadecimal fixtures. `retained_counterexamples_are_canonical_bytes_with_one_repeated_record` requires each to equal the canonical one-zero header, two copies of its record, and the documented tail.

`cargo xtask prepare-fuzz-corpus` materializes each fixture as a selector-5 seed for the `segment_format` target. `seed_preparation_preserves_a_replayable_recovery_counterexample` feeds each emitted input to the runtime classifier and requires the duplicate refusal. With the correction reversed, `cargo test --locked --package xtask --bin xtask seed_preparation_preserves` fails with `materialized recovery-duplicate-records-partial-record-header did not trigger duplicate refusal`.

Selector 5 of `fuzz/fuzz_targets/segment_format.rs` now requires the bytes before any record-header, record or seal truncation to classify as a reusable prefix. The fuzz crate passes `cargo check` and Clippy on stable Rust.

The fuzz target itself was not executed for this change: neither a single-input replay nor a campaign. The relation in selector 5 is therefore not calibrated at run time. To replay it with the pinned toolchain in `fuzz/campaign.env`:

```sh
cargo xtask prepare-fuzz-corpus
cargo +nightly-2026-07-24 fuzz run segment_format fuzz/corpus/segment_format/recovery-duplicate-records-partial-seal -- -runs=1 -timeout=5 -rss_limit_mb=1024
```

## Assertion calibration

Each row is a temporary production or fixture mutation, applied alone to the corrected tree and then reversed. Every mutation compiled, and `cargo test --locked --test recovery_duplicate_tail` failed at the named law. The restored tree passed all thirteen laws.

| Broken contract | Replay patch | Observed failure |
| --- | --- | --- |
| Identity is checked before partial-seal framing | [identity before seal framing](duplicate-tail-refusal/identity-before-seal-framing.patch) | `contradictory_partial_seal_after_duplicates_keeps_its_seal_refusal`: `wrong refusal boundary: Record { source: DuplicateRecordIdentity` |
| Partial record-header framing is not checked | [dropped tail framing](duplicate-tail-refusal/dropped-tail-framing.patch) | `contradictory_partial_record_header_after_duplicates_keeps_its_header_refusal`: `wrong refusal boundary: Record { source: DuplicateRecordIdentity` |
| Identity is checked before record decoding | [identity before record decoding](duplicate-tail-refusal/identity-before-record-decoding.patch) | `corrupt_complete_record_after_duplicates_keeps_its_record_refusal`: `wrong refusal boundary: Record { source: DuplicateRecordIdentity` |
| A reusable prefix skips the identity check | [reusable without identity](duplicate-tail-refusal/reusable-without-identity.patch) | The control: `duplicate records were classified as reusable`. Both sweeps: `left: Reusable { record_count: 2, length: 354 }` at `Case { sequence: [0, 0], tail: Absent }` |
| A canonical partial seal reports the wrong observed length | [wrong seal coordinate](duplicate-tail-refusal/wrong-seal-coordinate.patch) | Both sweeps: `left: Truncated(Seal { offset: 64, required: 128, observed: 15 })` against `observed: 16` at `Case { sequence: [], tail: SealPrefix { length: 16 } }` |
| The refusal reports a false duplicate offset | [wrong duplicate diagnostic](duplicate-tail-refusal/wrong-duplicate-diagnostic.patch) | Nine laws: `duplicate_offset: 64` against `duplicate_offset: 209` |
| A retained fixture drifts from the canonical bytes | [drifted fixture](duplicate-tail-refusal/drifted-fixture.patch) | `retained_counterexamples_are_canonical_bytes_with_one_repeated_record` and both partial-seal laws |

To replay a row, apply one patch to a clean checkout of the corrected tree, touch the changed file, run the command, reverse the patch, touch the file again and rerun. The patches do not belong in a committed production tree.

## Limits

- The runs were native on macOS with Rust 1.96.0 and the committed lockfile, not in an isolated container. Per-test resource ceilings and denied network egress are not enforced.
- The classifier is read-only slice classification. No filesystem discard was executed, before or after the correction; the defect was erroneous authorization, not observed deletion.
- The truncation path now allocates the identity index, bounded by the caller's record limit, and decodes the complete records a second time. No allocation or throughput measurement was taken.
- A complete sealed segment with duplicate records is covered by the existing `duplicate_logical_identity_reports_both_physical_coordinates` law, not by new evidence here.

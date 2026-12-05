# Catalog admission scan-cost evidence

Change kind: test-evidence correction for #168, found by the T-12.1 audit under #131. Owner: `@flyingrobots`. The subject is product behavior: the work `ChecksummedCatalog::admit` performs for `KEEP-CATALOG-004`. Production behavior, durable formats and public API are unchanged.

## Claim

The `admit` documentation and the [catalog format page](../formats/store/catalog.md) promise that admission scans each referenced segment exactly once, from byte 64 through the declared record count. The consequence of breaking it is admission cost that grows with the entry count times the segment size instead of with the segment size.

## Measured quantity and oracle

Admission is pure computation over borrowed bytes. No port, artifact or return value exposes how much scanning it performed, so the measurement needs one observation seam. `src/adapters/segment_scan_meter.rs` is compiled only under `cfg(test)`. The shared record decoder, `segment_record_cursor_decode::decode`, reports each top-level record it completes: its logical identity, its absolute offset in its segment and its complete byte length. The admission cursor, the public record iterator and recovery classification all decode through that one function. The meter is thread-local and retains nothing unless a measurement is open. Each law opens one immediately before one `admit` call and closes it immediately after, so segment admission and catalog construction in the arrangement are excluded.

The measured quantity is therefore the multiset of records decoded during exactly one `admit` call, one element per decode. It observes the work of scanning, not a call site: starting the scan from another function, or restructuring the grouping, leaves it unchanged, and decoding any record again, or failing to decode one, changes it. Decode order is discarded, because the order in which segments are scanned is not part of the promise.

The expected value is specified, not read back from the code under test. For chosen chunk payloads, one pass decodes each payload's record exactly once, at the offset given by the 64-byte segment header plus the preceding records, with length `payload_length + 144`; these figures come from the frozen [segment](../formats/store/segment.md) and catalog format pages. The fixture also refuses its own output unless each sealed segment's length equals 64 header bytes, those record bytes and 128 seal bytes. The comparison is exact multiset equality, so the laws refuse extra scanning, a scan that stops short, and a scan that decodes one record twice while skipping another.

An earlier version of these laws compared only two totals, records decoded and record bytes. Review showed that totals do not establish one decode per record: in the eight-record fixture, decoding records 0 and 3 twice and skipping records 1 and 2 still gives 8 decodes and 1,300 bytes, because 145 + 160 = 150 + 155. The multiset comparison closes that gap, and the calibration below includes that scan.

## Tests

The laws are in `src/adapters/catalog_admission_scan_cost_tests.rs`, with fixtures in `catalog_admission_scan_cost_tests/packed_chunk_segments.rs`. They are in-crate because the seam is private; they call `admit` through the public types. Each is small: one process, memory only.

| Law | Fixed inputs | Expected decodes |
| --- | --- | --- |
| `admission_decodes_every_supplied_record_once_under_every_packing` | Twelve payloads packed as 12, 6+6, 1+3+8, 8+3+1 and twelve single-record segments, each supplied in packed and reversed order | Each of the 12 records once (2,070 record bytes) in every case |
| `admission_scan_work_grows_only_with_the_supplied_segment_records` | For a count of 0, no segment is supplied and an empty catalog is admitted; for 1, 2, 4, 8 and 16, one segment of that many records, every record named by an entry | For 0, no decode: 0 records and 0 bytes; otherwise each record of the segment once |
| `admission_scan_work_over_one_segment_ignores_how_many_entries_name_it` | One fixed eight-record segment; catalogs naming records {0}, {7}, {0, 7}, {1, 3, 5, 7} and all eight | Each of the 8 records once (1,300 record bytes) in every case |

Payload `i` is `5i + 1` bytes of the value `i`, so every record differs in content and length. Each law also checks the exact logical outcome beside the cost: the admitted record count, the exact payload bytes of every named record, and the absence of every record no entry names. Only the third law has unnamed records, so only it exercises the absence assertion. The partial catalogs for the third law keep the entries at chosen record offsets from the complete catalog, restate the header count and length, and are resealed by the independent oracle in `tests/catalog/format_oracle.rs`.

## Calibration

Laws at `6cff08033c0b`, on production base `982da5633c73b3160cbb40a95c9c0d4570d74817`. Command: `cargo test -p keep --lib --locked scan_cost`. Each mutation below changed one production file, was observed, and was restored; after the last restoration and a rebuild of the touched files, all three laws pass in debug and release.

### Scan assertion

These mutations changed only `src/adapters/catalog_entry_plan.rs`. Each RED is the failure of the scan assertion, whose message begins `admission must decode exactly the supplied records, each once` and then prints both multisets.

| Violated behavior | Production mutation | Observed runtime RED |
| --- | --- | --- |
| Each referenced segment is scanned once | A second `bind_segment(group)?` in the group loop | All three laws fail; `12 records packed [12] supplied in packed order` completed 24 record decodes where one pass has 12 |
| Scan work does not grow with the entry count | `bind_segment(group)?` repeated once per entry in the group | All three laws fail; the same case completed 144 decodes where one pass has 12; `entries for records [0, 7] of 8` completed 16 where one pass has 8 |
| Every record is decoded, none twice | `bind_segment` rewritten to walk record headers, then decode record 0 in place of record 1 and record 3 in place of record 2 | `entries for records [0] of 8` fails: it completed 8 record decodes where one pass has 8, and the multisets differ |

The second mutant is equivalent to the unmutated code when one entry names the segment, so the single-entry cases pass under it and the multi-entry cases fail.

The third mutant is the scan the totals could not see. Under it the earlier totals-only laws (head `e76d7c593dfb`) raised no scan-assertion failure: the catalogs naming records {0}, {7} and {0, 7} passed, and the laws went red only where an entry named a skipped record and admission refused with `LocationNotTopLevel`. With the multiset comparison the first of those catalogs fails at the scan assertion. Under this mutant the other two laws name every record, so they still stop at the same admission refusal before reaching the scan assertion.

The first commit of the laws ran with the decoder not yet reporting to the meter, and all three failed with no observed decoding, which shows the laws do not pass without the observation.

### Logical-outcome assertions

The scan mutants above bind the right records, so they leave these three assertions passing. Each was made to fail on its own by one mutation of `src/adapters/admitted_catalog.rs`, with the scan untouched.

| Assertion | Production mutation | Observed runtime RED |
| --- | --- | --- |
| `admitted logical record count` | `record_count` returns the entry count plus one | All three laws fail at this assertion; `12 records packed [12] supplied in packed order`: left 13, right 12; `0 entries over 0 segment(s)`: left 1, right 0 |
| `resolved payload bytes` | A successful lookup returns the first binding instead of the one found | All three laws fail at this assertion; `2 entries over 1 segment(s)`: left `[0]`, right `[1, 1, 1, 1, 1, 1]` |
| `a record no entry names resolved` | A failed lookup falls back to the first binding | The third law fails at this assertion for `entries for records [0] of 8`; the other two laws have no unnamed record and pass |

Oracle-repair receipt for the deleted assertion: under the first two scan mutants `catalog_admission_does_not_rescan_segment_records_per_entry` still passed (`cargo test --locked --test catalog_locations catalog_admission_does_not_rescan`: 1 passed), because the mutants keep one `.record_cursor()` spelling and the `entries.chunk_by_mut` text. It was deleted before the third mutant was written.

## Deleted assertion

`tests/catalog_locations.rs::catalog_admission_does_not_rescan_segment_records_per_entry` is deleted. Deletion criterion: it fails calibration. It read two source files as text, never ran admission, and passed while production scanned every segment twice or once per entry, so it could not establish the runtime behavior its name claimed and it froze the implementation's spelling. The three laws above replace it and carry the risk it named.

## Execution profile

Rust 1.96.0, macOS (Darwin 27, arm64), debug and release test profiles, no feature gate. The laws consult no clock, random source, filesystem, network, thread or sleep, and enumerate fixed inputs, so there is no seed, no variance and no timing threshold. This is a deterministic count, not a performance experiment; it says nothing about elapsed time. The laws ran ten consecutive times in each profile without failure. The repository's Docker Linux profile was not run for this record. By the owner's decision for #168, the hosted `Rust quality gates` run on the pull request head, which runs the debug and release suites on Linux, stands in for the Docker checks and is the Linux receipt; the pull request records the run and the head it ran on.

## Ceilings

Proposed: small size, one process and one thread per law, memory only, no filesystem or network, milliseconds per law. Enforced: none of these. Ordinary Cargo execution does not enforce per-test time, memory or filesystem ceilings, as [the enforcement profile](../testing/enforcement.md) records. This record does not close or waive that gap.

## Replay

Run `cargo test -p keep --lib --locked scan_cost`, adding `--release` for optimized execution. The inputs are enumerated in the source, so there is no seed or schedule to record and no reducer; every assertion names its packing, supply order or selection, which identifies the failing case directly. No counterexample was found in the unmutated implementation, so none is committed.

## Failure model

Not applicable. Admission reads borrowed memory and writes nothing: there is no persisted state to observe, no fault to inject, and no process-death or power-loss assumption, so no fault matrix exists for this claim.

## Limits and blind spots

- The meter sees work that reaches the shared record decoder. Scanning that bypasses it, such as a raw byte search or a second decoder, is invisible; review still owns that.
- Only accepted admissions are measured. The work done before a refusal is not bounded by these laws.
- Inputs are chunk records, at most sixteen records and twelve segments. Layout records and larger catalogs are not exercised; nothing here is an asymptotic proof.
- The laws establish which records are decoded, not how. Each decode is one full record admission; partial reads of a record that never complete a decode are invisible.
- The laws bound decoding work only. Sorting, the segment index, allocation counts and elapsed time are not measured, and no bound on them is claimed.
- Expected identities use `ChunkId::hash_bytes`, shared with production; the independent identity corpus remains the evidence for hashing.
- The meter and its call exist only in test builds, so the laws describe the library as compiled for tests. No code compiled outside `cfg(test)` changes; the compiled library was not compared. The call sits after a record is fully admitted and does not affect what the decoder returns.

Delete these laws only if the single-scan promise is removed from the catalog contract, or a stronger and cheaper independently calibrated measurement subsumes them. Remove `segment_scan_meter` with them.

# Catalog admission scan-cost evidence

Change kind: test-evidence correction for #168, found by the T-12.1 audit under #131. Owner: `@flyingrobots`. The subject is product behavior: the work `ChecksummedCatalog::admit` performs for `KEEP-CATALOG-004`. Production behavior, durable formats and public API are unchanged.

## Claim

The `admit` documentation and the [catalog format page](../formats/store/catalog.md) promise that admission scans each referenced segment exactly once, from byte 64 through the declared record count. The consequence of breaking it is admission cost that grows with the entry count times the segment size instead of with the segment size.

## Measured quantity and oracle

Admission is pure computation over borrowed bytes. No port, artifact or return value exposes how much scanning it performed, so the measurement needs one observation seam. `src/adapters/segment_scan_meter.rs` is compiled only under `cfg(test)`. The shared record decoder, `segment_record_cursor_decode::decode`, reports each top-level record it completes and that record's complete byte length. The admission cursor, the public record iterator and recovery classification all decode through that one function. The meter is thread-local, and each law resets it immediately before one `admit` call and reads it immediately after, so segment admission and catalog construction in the arrangement are excluded.

The measured quantity is therefore the pair (records decoded, complete record bytes decoded) during exactly one `admit` call. It counts the work of scanning, not a call site: starting the scan from another function, or restructuring the grouping, leaves it unchanged, and decoding any record again changes it.

The expected value is specified, not read back from the code under test. For chosen chunk payloads, one pass decodes one record per payload and `payload_length + 144` bytes per record; both figures come from the frozen [segment](../formats/store/segment.md) and catalog format pages. The fixture also refuses its own output unless each sealed segment's length equals 64 header bytes, those record bytes and 128 seal bytes. The comparison is exact equality, so the laws refuse both extra scanning and a scan that stops short.

## Tests

The laws are in `src/adapters/catalog_admission_scan_cost_tests.rs`, with fixtures in `catalog_admission_scan_cost_tests/packed_chunk_segments.rs`. They are in-crate because the seam is private; they call `admit` through the public types. Each is small: one process, memory only.

| Law | Fixed inputs | Expected work |
| --- | --- | --- |
| `admission_decodes_every_supplied_record_once_under_every_packing` | Twelve payloads packed as 12, 6+6, 1+3+8, 8+3+1 and twelve single-record segments, each supplied in packed and reversed order | 12 records, 2,070 bytes in every case |
| `admission_scan_work_grows_only_with_the_supplied_segment_records` | One segment of 0, 1, 2, 4, 8 and 16 records, every record named by an entry | The record count and specified record bytes of that segment |
| `admission_scan_work_over_one_segment_ignores_how_many_entries_name_it` | One fixed eight-record segment; catalogs naming records {0}, {7}, {0, 7}, {1, 3, 5, 7} and all eight | 8 records, 1,300 bytes in every case |

Payload `i` is `5i + 1` bytes of the value `i`, so every record differs in content and length. Each law also checks the exact logical outcome beside the cost: the admitted record count, the exact payload bytes of every named record, and the absence of every record no entry names. The partial catalogs for the third law keep the entries at chosen record offsets from the complete catalog, restate the header count and length, and are resealed by the independent oracle in `tests/catalog/format_oracle.rs`.

## Calibration

Test source `9806c8abac4cf1f0c54a6e7983c774b87f655a77`, decoder wiring `5ce114d15622e2624b6fa9d718c4eaa7b0924e04`, on production base `982da5633c73b3160cbb40a95c9c0d4570d74817`. Each mutation changed only `src/adapters/catalog_entry_plan.rs` and was restored afterwards. Command: `cargo test -p keep --lib --locked scan_cost`. Every RED below is a failure of the scan-work equality assertion; the logical-outcome assertions before it passed, because both mutants still bind the right records.

| Violated behavior | Production mutation | Observed runtime RED |
| --- | --- | --- |
| Each referenced segment is scanned once | A second `bind_segment(group)?` in the group loop | All three laws fail; for example `12 records packed [12] supplied in packed order`: observed 24 records and 4,140 bytes, expected 12 and 2,070 |
| Scan work does not grow with the entry count | `bind_segment(group)?` repeated once per entry in the group | All three laws fail; the same case observes 144 records and 24,840 bytes; `entries for records [0, 7] of 8` observes 16 records and 2,600 bytes, expected 8 and 1,300 |
| The meter observes decoding at all | The decoder does not report to the meter (the first commit) | All three laws fail with zero observed work against the expected nonzero pass |

The second mutant is equivalent to the unmutated code when one entry names the segment, so the single-entry cases pass under it and the multi-entry cases fail. After restoring the file and invalidating its build artifacts, all three laws pass.

Oracle-repair receipt: under both mutants the deleted `catalog_admission_does_not_rescan_segment_records_per_entry` still passed (`cargo test --locked --test catalog_locations catalog_admission_does_not_rescan`: 1 passed), because the mutants keep one `.record_cursor()` spelling and the `entries.chunk_by_mut` text.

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
- The laws bound decoding work only. Sorting, the segment index, allocation counts and elapsed time are not measured, and no bound on them is claimed.
- Expected identities use `ChunkId::hash_bytes`, shared with production; the independent identity corpus remains the evidence for hashing.
- The meter and its call exist only in test builds, so the laws describe the library as compiled for tests. The call sits after a record is fully admitted and does not affect what the decoder returns.

Delete these laws only if the single-scan promise is removed from the catalog contract, or a stronger and cheaper independently calibrated measurement subsumes them. Remove `segment_scan_meter` with them.

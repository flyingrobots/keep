# Fuzzing Keep

The `keep-fuzz` workspace holds runtime fuzz targets outside the production
crate. Compile and lint them on stable Rust; run coverage-guided campaigns with
the pinned nightly, `cargo-fuzz` version, and resource bounds in
[`campaign.env`](campaign.env).

## Campaign policy

`campaign.env` is the single reviewed source for smoke and scheduled campaign
versions and resource limits. `cargo xtask fuzz` parses that file without shell
substitution and refuses missing, duplicate, unknown, malformed, or
out-of-bound values.

The external `cargo fuzz build` process uses the reviewed build timeout. Each
`cargo fuzz run` process uses its profile's exploration budget plus the
reviewed process-grace interval; the addition is checked before execution.
Expiry terminates and reaps the complete child process group. The grace
interval covers Cargo startup and libFuzzer shutdown without enlarging
libFuzzer's exploration budget.

The Rust task compares `cargo fuzz list` with the checked-in target files,
sorts the exact target names, bounds child-process output, and exercises every
target even if an earlier target fails. Run:

```bash
cargo xtask fuzz describe --profile smoke
cargo xtask fuzz describe --profile scheduled
```

See [the contributor workflow](../CONTRIBUTING.md) for exact local
installation and execution commands.

## Deterministic seeds

Run:

```bash
cargo xtask prepare-fuzz-corpus
```

The Rust task materializes bounded, ignored seed files under `fuzz/corpus/`.
Identity parser seeds come from the canonical Golden File Worldline identity
table. CDC seeds reproduce registered minimum, natural-boundary, probe-carry,
forced-maximum, and multi-chunk witnesses.

The `golden_protocol` seeds deterministically reach all five corpus table
schemas plus canonical case, canonical decimal, invalid-identity
classification, and mutation parsing under the campaign's one-mebibyte input
bound.

The `repository_json` target feeds arbitrary bytes through the same
duplicate-refusing parser used for the documentation-tool manifest and lock
graph. Its facade refuses inputs over one mebibyte before parsing; integration
laws cover valid nested JSON, malformed bytes, excessive nesting, and duplicate
members below an enclosing object and array.

The `architecture_witness` seeds are the four golden witnesses under
`conformance/architecture-witness/v1`. The target feeds arbitrary bytes through
the strict decoder of the
[Keep Architecture Witness](../docs/formats/architecture-witness/README.md)
and, for every admitted record, requires the re-encoded bytes to equal the
input and to decode to the same value. The decoder refuses input over 61,440
bytes before parsing and nesting deeper than three; integration laws in
`xtask/tests/architecture_witness_fuzz.rs` cover a golden record, a duplicate
member, and both bounds.

The `layout_record` seeds are the four exact canonical binary records derived
from the reviewed hexadecimal fixtures. The target feeds arbitrary bytes
through the bounded decoder and, for every admitted record, requires exact
decode-encode byte equality plus successful expected-`LayoutId` admission.

The `catalog_format` seeds select the public catalog and publication-head
decoders. Canonical generation-1, generation-2, and two-record bundle
artifacts keep mutations inside framing, ordering, coordinate, checksum, and
digest validation; every admitted value must retain its exact input bytes.

The `retention_format` seeds select the public retention-root,
retention-manifest, and retention-head decoders. The canonical one-root
generation keeps mutations inside framing, semantic, ordering, checksum, and
digest validation; every admitted value must retain its exact input bytes.

The `format_marker` seeds select the public `FORMAT` marker decoder: the canonical marker, an unsupported version, and a corrupt checksum. Every admitted input must be exactly the one registered marker and retain its exact bytes.

The `gc_format` seeds select the public GC retirement-intent and
retirement-receipt decoders. The receipt seed carries its exact intent
dependency behind a length frame so mutations exercise cross-record binding
as well as framing. Every admitted value must re-encode byte-for-byte through
its public canonical encoder and preserve its semantic value; intents also
preserve both reported digests. The canonicality relation complements the
independent conformance vectors and does not prove specification correctness
when encoder and decoder share a defect.

The `segment_format` seeds select the public segment-header, record-header,
complete-record, seal, and complete-segment boundaries. Canonical empty,
one-record, and bundled segments keep mutations inside the nested parsers;
every admitted fixed-width value must re-encode byte-for-byte, and every
admitted segment must retain its exact bytes and declared record count. The recovery selector also invokes whole-byte stage classification and requires every available fixed seal byte in a discardable truncation to match the independently specified format. Its permanent unsupported-version counterexample lives in `tests/fixtures/recovery/` and is replayed by ordinary runtime tests as well as seeded fuzzing. The selector also requires the bytes before any record-header, record or seal truncation to classify as a reusable prefix; three duplicate-record counterexamples with incomplete tails are seeded from the same fixture directory. Run
the reviewed smoke campaign across every registered target with:

```bash
cargo xtask prepare-fuzz-corpus
cargo xtask fuzz run --profile smoke
```

The generated corpus is derived test state, not protocol authority. The
canonical identities, source recipes, and expected boundaries remain under
`conformance/`. Fuzzing may add or minimize files beneath `fuzz/corpus/`
without changing those authoritative fixtures.

## Retained derived state

The scheduled workflow restores an evolving `fuzz/corpus/` through GitHub's
cache service, reapplies deterministic seeds, runs every target, and minimizes
each successful corpus. Every run attempt receives a unique immutable cache
key and may restore the newest compatible prefix.

The cache is disposable acceleration, not evidence or protocol authority. A
missing cache is normal absence. A failed restore is discarded before seed
preparation. GitHub may evict the cache at any time without affecting the
lawfulness of the campaign.

Before use and retention, `cargo xtask fuzz check-corpus` refuses links,
nonregular files, unknown target directories, oversized inputs, excess files,
and excess total bytes under the limits in `campaign.env`. Refused restored
state is discarded; refused post-campaign state is neither cached nor
uploaded.

The workflow retains minimized corpus evidence and runtime failure artifacts
for the finite periods declared in `campaign.env`. A confirmed crash, timeout,
or out-of-memory input must be minimized and promoted into a committed
deterministic regression test; an artifact or cache alone never closes the
defect.

## Benchmark report admission

The `benchmark_report` target calls the production report parser through the
`benchmark-report-fuzz` feature, with task execution and host capture disabled.
Its coordinates are fixed to the committed historical baseline. Seed
preparation materializes that complete canonical report under the derived,
ignored corpus; no host measurement or new performance baseline is implied.
The facade performs no filesystem, process, clock or network operations.

The parser enforces a one-MiB input ceiling and preserves typed encoding,
canonical row, metadata, counter-width and arithmetic refusals. Unit laws
verify that the seed reaches admission and corrupted bytes refuse; these
prevent an always-refusing facade from passing solely because it never panics.
Run this target with the same pinned nightly and resource bounds as the other
targets. Campaign success is bounded exploration evidence, not proof that all
malformed reports have been enumerated.

## Transfer sample admission

The `transfer_samples` target drives `keep-benchmark`'s recorded `samples.tsv` parser through the `transfer-sample-fuzz` feature, which adds one bounded admission function and changes no admission rule. The first four input bytes choose the byte bound as a little-endian `u32`, so the campaign reaches the bound within its one-MiB input ceiling; the rest is the sample file. The production bound is 64 MiB.

The target asserts three oracles: admitted input never exceeds the chosen bound; an admitted record rewrites to bytes the parser admits again; and that rewrite is a fixed point. Seed preparation materializes a committed run from the #72 evidence under an unlimited bound, and a CRLF file at exactly its bound and four bytes short of it. Reintroducing the CRLF undercount that the review of #316 found makes the short seed panic with `admitted 177 bytes past a 173-byte bound`.

Linking `keep-benchmark` also links `allocation-counter`, which installs a counting global allocator in this one target's binary; it wraps the system allocator and changes no parser behaviour. `cargo-deny` covers the added `allocation-counter`, `cpu-time` and `winapi` crates, which are already in the root workspace's lockfile at the same versions.

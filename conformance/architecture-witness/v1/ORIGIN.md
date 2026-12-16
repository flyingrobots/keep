# Architecture Witness Corpus Origin

## Provenance

- Created: 2026-12-05, for issue
  [#282](https://github.com/flyingrobots/keep/issues/282).
- Governing specification:
  `docs/formats/architecture-witness/README.md`.
- Governing decision: the ruling of 2026-12-05, idea 1, the Keep
  Architecture Witness.
- Limitation source: `conformance/architecture-zoo/v1/manifest.tsv`.
- Policy inputs: the constants of the resolver under
  `xtask/src/source_structure/import_direction/`, and the exception register
  and its ceiling under `xtask/src/source_structure/`.
- Independent digest executable: `b3sum` 1.8.5.
- Byte-assembly tools: `printf`, `xxd`, `awk`, `sed` and `sort` in a POSIX
  shell.

## Revisions

The corpus was built three times on 2026-12-05 and a fourth time on 2026-12-15, before any witness was emitted.

1. The first build had a policy preimage without the crate root file and
   register entries of three fields (file, name and an issue number as
   owner). Its digests were `e7299037…` for `main` and `82bfaa48…` for the
   exception policy.
2. Review asked for the crate root file in the preimage, for register
   entries to carry the register's five fields, and for a witness that pins
   escaping and array order. Every file was rebuilt by the procedure below;
   `escaped.witness.json` is new. Its digests were `0fb27342…` and
   `5fadecd8…`.
3. The preimage's integers were little-endian in the first two builds. They
   were made big-endian, as Keep's other identity preimages are. Both
   preimages and digests and the four witnesses, which carry a digest, were
   rebuilt by the procedure below. Its digests were `8d3346da…` and
   `40751a50…`.
4. On 2026-12-15, review found that the preimage left out two limits that refuse input: the use-tree group depth (`GROUP_DEPTH_LIMIT`, 16, in `import_direction/use_tree.rs`) and the inline module depth (`INLINE_MODULE_DEPTH_LIMIT`, 16, in `import_direction/module_source.rs`). They were added as fields 15 and 16. Both preimages were rebuilt by the procedure below, now 211 and 359 bytes; the first 195 and 343 bytes of each are byte-for-byte the third build's files, which the shell procedure reproduced before the two new fields were appended. The digests became `95bc7e86…` for `main` and `e3826e43…` for the exception policy, and the four witnesses were brought to them as described under [Witnesses](#witnesses).

Each time the fixtures were committed before the code that must reproduce
them, and the laws that compare the two failed first.

## Construction

The fixtures were built by a one-off shell procedure that did not run the
Rust encoder, the Rust decoder or the Rust preimage writer.

### Policy preimages

Each preimage was assembled as hexadecimal text, field by field, in the order
of the specification's preimage table:

1. the 27 bytes of `keep.architecture.policy/v1` through `xxd -p`, then `00`;
2. each `text` field as its byte length, printed with `printf '%08x'`, which
   is the big-endian `u32`, then its bytes through `xxd -p`;
3. each `u32` field printed with `printf '%08x'` and each `u64` field with
   `printf '%016x'`, most-significant byte first;
4. the mechanism identifier, rule version `1`, source prefix `src/`, crate
   root file `src/lib.rs` and adapter module `adapters`;
5. the governed modules in the order `authenticated_read`, `pipeline`,
   `store`, which is ascending byte order, after a count of three;
6. the ceiling and the register count, then for the exception policy the one
   entry's file, name, owner, retirement issue and decision record;
7. the seven bounds, each a `u64`: source bytes 1048576, module loads 2000, resolution depth 16, resolution lookups 1000, expanded segments 4096, use-tree group depth 16 and inline module depth 16.

The main preimage is 211 bytes and the exception preimage 359.

The fourth build ran exactly this procedure, saved as a throwaway POSIX `sh` script outside the repository and run as `sh preimage.sh main > main-policy.preimage.hex` and `sh preimage.sh exception > exception-policy.preimage.hex`:

```sh
set -eu
text() { printf '%08x' "$(printf '%s' "$1" | wc -c)"; printf '%s' "$1" | xxd -p | tr -d '\n'; }
u32() { printf '%08x' "$1"; }
u64() { printf '%016x' "$1"; }
{
  printf 'keep.architecture.policy/v1' | xxd -p | tr -d '\n'; printf '00'
  text 'keep.import-direction.resolver'
  u32 1
  text 'src/'
  text 'src/lib.rs'
  text 'adapters'
  u32 3; text 'authenticated_read'; text 'pipeline'; text 'store'
  if [ "$1" = exception ]; then
    u32 1; u32 1
    text 'src/store/reference_port_tests.rs'; text 'ReferenceStore'; text 'flyingrobots'
    text 'flyingrobots/keep#255'; text 'docs/adr/0004-hexagonal-boundary-architecture.md'
  else
    u32 0; u32 0
  fi
  u64 1048576; u64 2000; u64 16; u64 1000; u64 4096; u64 16; u64 16
  printf '\n'
}
```

Before committing, each new file's first 390 and 686 hexadecimal digits were compared with `diff` against the third build's committed files and were identical.

### Policy digests

Each hexadecimal preimage was decoded with `xxd -r -p` and the resulting
bytes were given to `b3sum --no-names`. The digests are that tool's output.
The production code computes the digest with the `blake3` crate, which is
the same algorithm from the same authors and not an independent design; the
independence is in the preimage bytes, which the tool hashed without any
Keep code.

### Witnesses

Each witness was written by one `printf` format string with the members
already in ascending order and no whitespace. Its inputs were:

- the full name of commit `99f8084e`;
- the tree state and the checker version, written literally;
- the policy digest from the step above;
- the limitation array, produced from the zoo manifest by `awk`: the rows
  with truth `violation` and resolver outcome `cannot-enforce`, and the rows
  with truth `lawful` and outcome `falsely-reports`, sorted by fixture name
  with `LC_ALL=C sort`. All 22 share one corpus coordinate, so that order is
  the record's order. The escaped witness has an empty array;
- the violation and exception arrays, written literally in ascending order.

In the clean, violation and exception witnesses no string needs an escape.
The non-ASCII character in the violation witness is U+00EF, written as its
two UTF-8 bytes.

In the escaped witness the escapes were typed by hand as the two-byte
sequences `\"` and `\\` in a single-quoted shell argument, which the shell
passes through unchanged: the checker version is the 19 characters
`0.0.0+"local"\build` and one violation name is the five characters `a"b\c`.
The two names U+FF5E and U+1F600 were typed as characters and placed in
UTF-8 byte order by hand, U+FF5E (`EF BD 9E`) before U+1F600
(`F0 9F 98 80`).

In the fourth build only the `policy_digest` value changed, so the witnesses were not retyped. In each committed witness the third build's 64-digit digest was replaced with the fourth build's `b3sum` output by `LC_ALL=C sed "s/<old>/<new>/"`, and the result was cut back to the file's original length with `head -c` so that no final newline was added. Each file kept its length (2,759, 2,864, 2,960 and 592 bytes), held the new digest exactly once, and was still reproduced byte for byte by `jq -cjS .`.

## Review controls

- The laws rebuild each witness from a typed value stated in
  `xtask/src/architecture_witness/tests.rs`, where the escaped strings are
  written with Rust escapes and the non-ASCII characters as `\u{...}`, and
  compare bytes. A fixture and the encoder must agree without either being
  derived from the other.
- `jq -cjS .` over each witness reproduces the file's bytes. `jq` is not an
  RFC 8785 implementation; it sorts members by code point, which is the same
  order for these ASCII names.
- The limitation set is derived again from the zoo manifest inside the laws,
  and its two counts are asserted as 17 and 5.
- The limitation array in the fixtures and the limitation set in the laws
  both come from the zoo manifest. A wrong row in the manifest would be wrong
  in both.
- No fixture contains a control-character escape; none can.

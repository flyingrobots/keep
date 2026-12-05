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
  `xtask/src/source_structure/import_direction/` at commit `99f8084e`.
- Independent digest executable: `b3sum` 1.8.5.
- Byte-assembly tools: `printf`, `xxd`, `awk`, `sed` and `sort` in a POSIX
  shell.

## Construction

The fixtures were built by a one-off shell procedure that did not run the
Rust encoder, the Rust decoder or the Rust preimage writer. They were first
committed with those three unimplemented, and the laws that compare them to
the implementation failed.

### Policy preimages

Each preimage was assembled as hexadecimal text, field by field, in the order
of the specification's preimage table:

1. the 27 bytes of `keep.architecture.policy/v1` through `xxd -p`, then `00`;
2. each `text` field as its byte length, printed with `printf '%08x'` and
   reordered to little-endian by `sed`, then its bytes through `xxd -p`;
3. each `u32` and `u64` field printed as fixed-width hexadecimal and
   reordered to little-endian the same way;
4. the governed modules in the order `authenticated_read`, `pipeline`,
   `store`, which is ascending byte order, after a count of three;
5. the ceiling and the register count, then for the exception policy the one
   entry's file, name and owner;
6. the five bounds: 1048576, 2000, 16, 1000 and 4096.

The values are those the specification gives for `main`. The main preimage
is 181 bytes and the exception preimage 244.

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

- the full name of commit `99f8084e` from `git rev-parse`;
- the tree state, written literally;
- the policy digest from the step above;
- the limitation array, produced from the zoo manifest by `awk`: the rows
  with truth `violation` and resolver outcome `cannot-enforce`, and the rows
  with truth `lawful` and outcome `falsely-reports`, sorted by fixture name
  with `LC_ALL=C sort`. All 22 share one corpus coordinate, so that order is
  the record's order;
- the violation and exception arrays, written literally in ascending order.

No string in any witness needs an escape, so the string rule was satisfied by
writing each value as itself. The non-ASCII character in the violation
witness is U+00EF, written as its two UTF-8 bytes.

## Review controls

- The laws rebuild each witness from a typed value stated in
  `xtask/src/architecture_witness/tests.rs` and compare bytes, so a fixture
  and the encoder must agree without either being derived from the other.
- The limitation set is derived again from the zoo manifest inside the laws,
  and its two counts are asserted as 17 and 5.
- The witnesses do not test the escape rules by example, because none needs
  an escape. The escape rules are tested by mutation and by the generated
  law, whose alphabet includes `"` and `\`.
- The limitation array in the fixtures and the limitation set in the laws
  both come from the zoo manifest. A wrong row in the manifest would be wrong
  in both.

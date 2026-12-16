# Which version the layout identity preimage binds

Status: investigation for
[#300](https://github.com/flyingrobots/keep/issues/300), dated 2026-12-05.
Every `path:line` below is at commit
`99f8084eda4512cf0bcab6a95faffc339dd5cfe2` on `main`. This page answers
unclear item 2 of the
[layout identity map](layout-identity-derivation.md#unclear-items). It
changes no constant, preimage or identity. Editorial and owner review are
pending.

## Answer

**Yes. Today, if `FORMAT_VERSION` changed and the identity rule did not,
every `LayoutId` would change.** The version reaches the digest by three
routes, so splitting the constants would not prevent it:

1. `calculate_layout_id` hashes `FORMAT_VERSION` as the envelope integer
   (`layout_record_format.rs:45`).
2. The canonical record `P`, which the preimage also hashes, carries
   `FORMAT_VERSION` in its own header at bytes 16 and 17
   (`layout_record_encoder.rs:56`).
3. `record_checksum` hashes `FORMAT_VERSION` (`layout_record_format.rs:35`),
   and that checksum is the last 32 bytes of `P`.

A bump has a second consequence. `validate_format_version`
(`layout_header_decoder.rs:60-67`) refuses any header whose version is not
the current constant, so without a retained frozen version-1 decoder every
existing version-1 record would be refused, not only re-identified.

**Governing constraint.** The specification says migration "writes and
verifies a new layout with a new `LayoutId`; it never rewrites or reinterprets
an existing codec-1 identity"
(`docs/formats/flat-chunk-layout-v1/README.md:390-392`). No option below may
change an existing `LayoutId` without a migration.

The specification does not say which constant the envelope integer is. It
writes the literal `u16be(1)`. The code and the specification agree on every
byte today because every version constant is `1`. They would disagree on the
coordinate's `identity_version` field the first time the two constants
differ.

The owner decision is the [open question](#open-question-for-the-owner)
below. This page recommends nothing.

## Facts

### What each constant is named for and where it is used

| Constant | Defined | Named for | Used |
| --- | --- | --- | --- |
| `FORMAT_VERSION` | `src/adapters/layout_record_format.rs:6` | The record format: the header `format_version` field | Header encoder `layout_record_encoder.rs:56`; header decoder check `layout_header_decoder.rs:61-67`; checksum preimage `layout_record_format.rs:35`; identity preimage `layout_record_format.rs:45` |
| `IDENTITY_VERSION` | `src/adapters/layout_id_binary.rs:7` | The binary coordinate's `identity_version` field | `LayoutId::encode_binary` `layout_id_binary.rs:24`; `parse_binary` check `layout_id_binary.rs:91-99` |
| `IDENTITY_VERSION` as a persisted check | `src/adapters/layout_id_binary.rs:7` | The same constant | `retention/root_anchor_prefix.rs:14` admits it at offset 75 of persisted retention root-anchor bytes, with `LAYOUT_CODEC` at offset 77 (line 15). The coordinate version is therefore also checked inside a durable record. |
| `VERSION` (text) | `src/adapters/layout_id_text.rs:12` | The literal `"v1"` in the text coordinate `keep:layout:v1:...` | `Display` (line 21) and the parse check (line 94). It is a string with no link to either integer constant. |
| `LAYOUT_CODEC` | `layout_record_format.rs:7` and `layout_id_binary.rs:8` | The layout codec | Two separate definitions, both `1` |

`calculate_layout_id` (`layout_record_format.rs:42-50`) hashes, in order, the
16-byte domain `KEEP:LAYOUT:ID\0\0`, `FORMAT_VERSION`, `LAYOUT_CODEC`, the
record, and the record length. `IDENTITY_VERSION` does not appear in it. It
has two callers: the encoder (`layout_record_encoder.rs:45`) and the
decoder's expected-identity check (`layout_record_decoder.rs:160`).

`record_checksum` (`layout_record_format.rs:29-40`) also hashes
`FORMAT_VERSION`, under its own domain.

`blob_id_binary.rs:7` defines a third `IDENTITY_VERSION`, for `BlobId`, and
`blob_id_text.rs:12` and `storage_profile_id_text.rs:12` hold their own
`"v1"` literals. They are outside this question. The record's other
identity-related integers (`CHUNK_IDENTITY_VERSION`,
`PROFILE_IDENTITY_VERSION`, `layout_record_format.rs:15-16`) version nested
identities, not the layout preimage.

### What the specification says the preimage binds

The layout specification is
[`docs/formats/flat-chunk-layout-v1/README.md`](../formats/flat-chunk-layout-v1/README.md).

- Preimage, lines 53-61: `BLAKE3-256(ASCII("KEEP:LAYOUT:ID\0\0") || u16be(1)
  || u16be(1) || P || u64be(length(P)))`.
- Lines 63-64: "The first integer is the layout identity-envelope version. The
  second is the layout codec. This is the envelope accepted by ADR-0002."
- Lines 67-69: "A different layout identity hash requires a new
  identity-envelope version."
- Lines 71-76 and 103-109: a `LayoutId` carries the envelope version, and the
  binary field for it is named `identity_version`. The specification
  therefore says the coordinate's `identity_version` is the preimage's
  envelope version.
- Lines 120-123 and 143-164: `P` is `fixed_header || entries ||
  record_checksum`, and the header holds `format_version` at offset 16.
- Lines 375-390: the compatibility commitments include the record, the
  checksum preimage, the `LayoutId` preimage and both coordinate forms.
  "Changing any of these requires a new layout codec", and the list names
  field order, checksum domain and canonical identity grammar.
- Line 5 gives "Format version: `1`" in the page header, with no sentence
  that relates it to the envelope version or says when it may change.

The decision record is
[ADR-0002](../adr/0002-separate-identity-from-physical-storage.md), lines
63-85: "Every layout identity version uses this envelope", with
`identity_version` defined as the "identity-envelope version" and "Unknown
versions and codec identifiers are refused." It does not mention a record
format version. The only other format-versioning decision,
[ADR-0010](../adr/0010-one-storage-format.md), lines 234-240, concerns segment
`format_version` and does not mention layouts.

### Whether the code and the specification agree

- On bytes: yes. The specification's `u16be(1)` equals `FORMAT_VERSION` and
  `IDENTITY_VERSION`.
- On the independent oracle: `verify_layout_id`
  (`tests/layout_oracle/support.rs:123-140`) hardcodes `1_u16` for the
  envelope, for the codec and for the coordinate's version, so it uses no
  constant and cannot distinguish them.
- On naming: no. The specification calls the first integer the
  identity-envelope version and says the coordinate field of that name
  carries it. The code hashes the record format constant and fills the
  coordinate from a different constant.

### What the golden vectors show

`conformance/layout/v1/layouts.tsv` holds the golden `layout_id` and
`layout_id_binary_hex` values. Every row has version `1` in all positions, so
the vectors fix the digest for `(1, 1)` and cannot show which constant a
future change should move.

### Throwaway experiment

I hashed the checked-in records with BLAKE3 over the specification's
preimage; "Reproduce the experiment" below has the steps. It reproduced
the golden digest for `empty` and `one-zero`
(`539516cc52fe7433e3a984a4e2a4877676673bb62d6203a88dfe1ce253c2c0f8` and
`887da23f1a7483359a78fc9a7fde80030ec2c4690603803f0ab7d0edb56575b8`), which
validates the harness. Then:

| Case | `empty` digest | `one-zero` digest |
| --- | --- | --- |
| Envelope `1`, record unchanged (golden) | `539516cc...c0f8` | `887da23f...75b8` |
| Envelope `2`, record unchanged | `80677125...6ef1` | `dcb0c195...7695` |
| Envelope `1`, header `format_version` byte set to `2` | `2b4966b2...c2bd` | `f8d9a1be...c99a` |

Both changes alone move the digest. The third row leaves the checksum stale,
so it is a record that decoding would refuse. It shows only that the header
bytes feed the digest. A real `FORMAT_VERSION = 2` moves the envelope integer,
the header bytes and the checksum together.

## Inferences

- A `FORMAT_VERSION` bump re-identifies every layout three ways over. Keeping the
  envelope integer at `1` through a separate constant would leave the header
  change in `P`, so identities would still change. The coincidence of equal
  constants hides nothing for the digest. It hides a question about the
  coordinate.
- If `FORMAT_VERSION` became `2` and `IDENTITY_VERSION` stayed `1`, the
  coordinate would say `identity_version = 1` while its digest was computed
  with envelope `2`. By the specification's lines 63-76 and 103-109 that
  coordinate would misdescribe its own preimage. No existing check would
  refuse it: `encode_binary` writes `IDENTITY_VERSION` without reference to
  the digest (`layout_id_binary.rs:24`), and `parse_binary` compares the field
  only to `IDENTITY_VERSION` (`layout_id_binary.rs:50,91-99`) and never
  hashes. If instead both constants
  moved together, a record format change would also force a new coordinate
  grammar even where the identity rule did not change.
- Under the specification's compatibility rule (lines 375-390), a change to
  the record layout requires a new layout codec, not only a new format
  version. Read that way, the format version is expected to change only with
  the codec, and the two moves are one event. The specification does not say
  so. This is a reading, not a stated rule.
- The risk the card names, reading two equal constants as one rule, is
  real: nothing in the code, the specification or the oracle ties them.

## Open question for the owner

Decided after this investigation: two versions, by option 3 below.
[ADR-0013](../adr/0013-canonical-layout-format-layer.md#the-identity-envelope-version-is-not-the-records-format-version)
records the decision. The question and options below stand as written on
2026-12-05.

When the record format version changes, should the layout identity
envelope version change with it?

- **Yes, one version.** The envelope integer is the record format version.
  Then the coordinate's `identity_version` and `FORMAT_VERSION` should be
  one fact.
- **No, two versions.** The envelope integer is an identity rule version
  that moves only when the preimage construction or hash changes. Then the
  preimage should hash `IDENTITY_VERSION` (or a shared constant), and the
  specification should say a record format change alone re-identifies layouts
  only through `P`.

## Options

None of these is chosen here.

1. **Nothing.** Accept that the constants are equal and the specification
   stays silent. The hazard above stays open until the first version change.
2. **Specification sentence only.** Add to the layout specification, after
   line 64, one sentence naming the source of the envelope integer and
   stating whether it moves with `format_version`. Code unchanged.
3. **Sentence plus a split.** State two versions, make
   `calculate_layout_id` hash `IDENTITY_VERSION`, and keep
   `FORMAT_VERSION` for the header and checksum. This changes no identity
   today, since both are `1`.
4. **Sentence plus a tie.** State one version, and replace the second
   definition with one shared constant, so the coordinate field and the
   preimage cannot diverge.

What each option means for the two extra places, the persisted
root-anchor check and the text `"v1"`:

- Option 1 leaves both as they are: three independent copies of one fact.
- Option 2 changes neither; the sentence should name all of them.
- Option 3 leaves the root-anchor check on `IDENTITY_VERSION`, which is
  consistent with its being a coordinate version, and leaves the text literal separate
  unless it is derived from the coordinate version.
- Option 4 misses both unless the shared constant also feeds
  `root_anchor_prefix.rs:14` and the text literal. A shared constant that
  skips them leaves stray copies, and the root-anchor copy guards persisted
  bytes.

Any of options 2 to 4 also needs a test that makes the oracle's three
hardcoded `1` values distinguishable, because the oracle cannot fail on this
today. No open card owns any of this. The nearest is
[#286](https://github.com/flyingrobots/keep/issues/286), which owns where the
derivation lives, not which version it binds. Choosing an option needs a new
card, which the owner would create.

## Limits

- The experiment used two records, one of them empty. It did not run the
  production decoder against an altered constant.
- No constant was changed and no test was run in the repository.
- The search covered `src`, `tests`, `docs` and `conformance`. A bumped
  constant's other readers were searched by name and literal, not by
  offset. A decision
  record outside `docs/adr` was not looked for.
- ADR-0002 line 85 and the specification's refusal rules (lines 94-95) were
  read as saying unknown versions are refused. I did not run the refusal
  corpus.

## Reproduce

```bash
git checkout 99f8084eda4512cf0bcab6a95faffc339dd5cfe2
grep -rn "FORMAT_VERSION\|IDENTITY_VERSION" src/adapters/layout_*.rs
grep -n "identity-envelope\|identity_version\|format_version" \
  docs/formats/flat-chunk-layout-v1/README.md
grep -n "identity_version\|envelope" \
  docs/adr/0002-separate-identity-from-physical-storage.md
grep -n "1_u16" tests/layout_oracle/support.rs
git grep -n "IDENTITY_VERSION\|FORMAT_VERSION\|LAYOUT_CODEC\|\"v1\"" -- \
  src/adapters/layout_*.rs src/adapters/retention/root_anchor_prefix.rs
```

### Reproduce the experiment

Run from the repository root with `bash`, `xxd`, `dd` and `b3sum` installed, as `bash repro.sh empty.layout.hex 1`. The script refuses to run under
another shell, because other shells print the escape sequences as text. It reads a
checked-in record fixture and builds the preimage `magic || u16be(envelope)
|| u16be(1) || P || u64be(length(P))`, where `P` is the whole record. It
hashes the preimage. With `flip` as third argument it first sets the low byte
of the header `format_version` (a big-endian `u16` at offset 16, so byte 17)
to `2`.

```bash
#!/usr/bin/env bash
set -euo pipefail
[ -n "${BASH_VERSION:-}" ] || { echo "run with bash" >&2; exit 2; }
fixture=$1; envelope=$2; flip=${3:-keep}
case $envelope in [0-7]) ;; *) echo "envelope must be one digit 0-7" >&2; exit 2;; esac
rec=$(mktemp); trap 'rm -f "$rec"' EXIT
xxd -r -p "conformance/layout/v1/$fixture" > "$rec"
if [ "$flip" = flip ]; then
  printf '\002' | dd of="$rec" bs=1 seek=17 conv=notrunc 2>/dev/null
fi
len=$(wc -c < "$rec" | tr -d ' ')
{ printf 'KEEP:LAYOUT:ID\0\0'; printf "\\000\\00$envelope"; printf '\000\001'
  cat "$rec"; printf '%016x' "$len" | xxd -r -p; } | b3sum --no-names
```

Arguments `empty.layout.hex 1`, `empty.layout.hex 2` and `empty.layout.hex 1
flip` give the three `empty` digests in the table; the same with
`one-zero.layout.hex` give the `one-zero` column. I checked all six by
feeding the same bytes to the repository's `blake3` crate, because `b3sum`
was not installed where I ran this, so the script itself was never run with `b3sum`.

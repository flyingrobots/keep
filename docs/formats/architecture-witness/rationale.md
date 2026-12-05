# Keep Architecture Witness Version 1 Rationale

## Decision

Keep defines the record `keep.architecture.witness`, version `1.0.0`: what one
run of the import-direction check examined, under which policy, by which
mechanism, and what it found. Its bytes follow a canonical JSON profile
scoped to this record, `keep.architecture.witness.json/v1`. The policy is
named by a BLAKE3 digest over a typed, domain-separated binary preimage,
`keep.architecture.policy/v1`.

This decision governs the record's members, its canonical bytes, its decoder,
its bounds and the policy digest. It does not govern emission: no command
writes a witness, and `cargo xtask source-structure-check` is unchanged.

The decision follows the ruling of 2026-12-05, which asked for a
machine-readable witness beside the checker's human-readable report, with the
checked commit, policy digest, checker version, governed modules, discovered
violations, known enforcement limitations and exceptions used, so that Keep
records what architecture was checked, under which rules, by which mechanism.
The format page is the [specification](README.md).

## Why JSON, and why a profile scoped to this record

The witness is meant to travel on the Parley-vous protocol, whose lines are
JSON. A binary record in the style of Keep's store formats could only travel
there as an opaque file, and a reader of the receipt could not see what was
checked.

Keep had no canonical JSON profile and no canonical JSON encoder when this
record was defined. ADR-0004 and the Rust standard require a named profile
for any JSON that crosses a boundary; neither defines one. Defining Keep's
general profile is a larger decision than this record needs, so this record
defines only what it uses.

**`keep.architecture.witness.json/v1` is not Keep's general canonical JSON
profile.** That profile remains future work under ADR-0004 and the roadmap's
operator-surface item. The profile here has four kinds of value and a nesting
bound of three because this record needs no more.

To generalize it, each of these would have to be decided, with golden and
mutation vectors of its own:

- how numbers other than unsigned integers below 2^53 are written, or that
  they are refused everywhere;
- whether `true`, `false` and `null` exist;
- member order for non-ASCII member names, with vectors that separate UTF-16
  order from UTF-8 byte order (no member name here is non-ASCII, so no vector
  here tells them apart);
- a nesting bound and a size bound that come from the caller and not from one
  record;
- whether strings are normalized, and the treatment of unpaired surrogates in
  input;
- where the encoder and parser live, since `xtask` is not a place a product
  crate may depend on.

### Why the rules agree with RFC 8785

Member order by UTF-16 code units and the string escaping rule are those of
RFC 8785 sections 3.2.3 and 3.2.2.2. Parley-vous uses the same member order
for its `inv` derivation. For the values this profile admits, its bytes are
RFC 8785's bytes, so a witness can be reproduced by any JCS implementation
and a later general profile built on RFC 8785 would not move them.

The profile does not adopt RFC 8785 whole. RFC 8785 serializes numbers as
ECMAScript does, which needs a floating-point formatting algorithm Keep has
no use for here and forbids by lint in this crate. The profile admits
unsigned integers only and caps them at 2^53 - 1, the largest integer every
JSON reader represents exactly and the maximum Parley-vous gives every
integer field.

### Why the encoder and decoder are hand-written

`AGENTS.md` forbids defining a durable format as serializer output and
forbids hashing or trusting serializer-owned values. The repository's
existing JSON reader, `unique_json`, parses into `serde_json::Value`, reports
`serde_json::Error`, and accepts whitespace, any member order and `1.0` for
`1`. It cannot name a noncanonical spelling. The writer here is about 100
lines and the parser about 280, with no new dependency.

## Why there is a decoder

A witness is an egress record, and Keep does not read witnesses back to make
a decision. The decoder exists because:

- the repository's rule is that a format has a decoder that parses,
  validates, then admits, and refuses what it cannot prove;
- the golden and corruption laws need a reader whose refusals are exact and
  typed, or a fixture's validity is only asserted;
- with no JSON Schema validator in the repository, the decoder is the one
  executable definition of a valid witness.

The decoder's final step re-encodes the admitted value and compares bytes.
Every noncanonical spelling known to the laws is refused earlier by name, so
no law reaches that comparison. It stays as the guard that fails closed if a
spelling was missed.

## Why the policy digest is not a hash of JSON

The digest identifies a rule set. It is computed over length-prefixed binary
fields under a domain string, in a fixed order written in the format page.
Hashing JSON would tie the identity of the rules to an encoder's choices and
would make the profile above identity-bearing. The binary preimage has no
escaping, no ordering question beyond the two sorted lists, and can be
rebuilt by hand: the committed fixture was.

The domain string is part of the preimage and not a keyed mode of BLAKE3, so
that the standard `b3sum` tool reproduces the digest from the fixture bytes.

Every field of the preimage is either fixed-width or length-prefixed, and the
two lists carry counts, so no two policies share a preimage.

### What the policy contains

The policy is everything that decides the verdict other than the source
being checked. The format page lists each input and each exclusion with its
reason. Two exclusions were choices:

- **The checker version is outside the policy.** If it were inside, every
  release of the checker would produce a new digest for unchanged rules, and
  the digest would stop answering "were these two commits held to the same
  rules". The rule version is inside instead. The cost is a discipline: a
  change to what the mechanism reports that changes no other input must raise
  the rule version. Nothing enforces that today.
- **The adapter name set of the name-set law is outside.** That mechanism
  does not exist on `main`. When it lands it takes its own mechanism
  identifier, and the preimage layout for that identifier adds the name set.
  A digest is only comparable between witnesses of the same mechanism, and
  the mechanism identifier is the second field of the preimage, so the two
  layouts cannot collide.

The bounds are inside because a bound turns a pass into a refusal: a tree
that resolves within 1,000 lookups and one that needs 1,001 get different
outcomes from the same rules.

## Record shape

### The record names itself

`format` and `format_version` are members of the record although Parley-vous
carries the same pair in a line's `_schema`. A witness saved to a file, or a
golden fixture, has no line around it. The pair plays the part magic bytes
and a version field play in Keep's binary formats.

### No checksum inside the record

Keep's binary formats carry a checksum. This record does not. A JSON object
cannot contain a checksum of its own canonical bytes without a second framing
rule that says which bytes are covered, and the witness is not a durable
store format: nothing in Keep reads one back and acts on it. Integrity in
transit belongs to the carrier, and Parley-vous records a SHA-256 for a
sidecar. Corruption of a stored witness that leaves it canonical is not
detected by the record itself. This is a known gap, accepted for version
`1.0.0`; signing and attestation are out of scope.

### The dirty tree

A working tree with changes has no commit that names what was checked. The
record keeps the commit, because it is still the most useful thing known,
and adds `tree`: `modified` says the commit names only the base. The
alternatives were to refuse to witness a modified tree, which loses the
evidence a developer most often produces, or to omit the commit, which loses
the base. `tree` is an enumerated string and not a boolean, so a third state
can be added by a version change without retyping the member.

### Violations carry no line

The issue that scoped this record sorted violations by path, then line, then
name. The resolver reports a file and a name; it does not report a line. A
`line` member would have to be invented or filled with a sentinel, so version
`1.0.0` has none and sorts by file, then name. Reporting source locations is
a SHOULD of the ruling on the replacement mechanism. A mechanism that reports
lines takes a new record version that adds the member and the sort key.

### Governed modules are names, not files

`governed_modules` lists the top-level module names the policy governs,
because that is the rule the resolver applies. Under the name-set law the
rule becomes "every module outside `adapters`" with a designation list; that
mechanism's witness may need a different member, which is a new record
version.

### Known limitations point into a corpus

A limitation is a pointer to a recorded program, by corpus coordinate and
fixture name, with the zoo's own word for how the mechanism gets it wrong.
The witness does not restate what the limitation is: the corpus does, and it
outlives the mechanism. The alternative, a free-text description per
limitation, could not be compared between witnesses.

### Closed decoder, open schema

Parley-vous schemas are open so that a minor version can add an optional
member. The Keep decoder admits exactly version `1.0.0` and refuses unknown
members, because Keep refuses what it cannot prove it understands. The
published schema file follows the Parley-vous convention and stays open. A
`1.1.0` witness is therefore valid against a `1.1.0` schema and refused by
this decoder until the decoder is extended.

### The `$id`

The schema's `$id` is
`https://flyingrobots.dev/keep/schemas/keep.architecture.witness/1.0.0`,
following the pattern Parley-vous uses for tool schemas. It is an identifier
and is not required to be served.

## Bounds

The record is bounded at 61,440 bytes: the 65,536 bytes above which a
Parley-vous record may move to a sidecar, less 4,096 bytes for the line
envelope. With today's 22 limitations a witness has room for roughly 1,300
violations of typical length. A check that finds more is refused a witness in
this version; the emitter decides whether to truncate with a count, split, or
use a sidecar, and each of those is a record change.

The nesting bound of three is the record's own depth. The parser recurses,
and the bound makes its stack use constant.

## Alternatives rejected

- **Reuse `unique_json` to decode.** Its refusals are strings and it has no
  notion of canonical form.
- **A binary record with magic bytes and a checksum.** It cannot be read
  inside a Parley-vous receipt.
- **Wait for the Parley-vous dependency decision.** The record is expressible
  without the dependency, and the dependency decision does not change it.
- **Add a JSON Schema validator.** A new dependency for a check the decoder
  already makes more strictly.
- **Put the commit in the policy digest.** The digest would never repeat.
- **Hash the witness's `governed_modules` and `exceptions_used` JSON as the
  digest.** It would cover only what was used, not the rules, and would hash
  serializer output.

## Open questions

- Whether a refused check should have a record of its own, so that "the check
  could not classify this tree" is as durable as a verdict.
- Whether the rule version should be derived, for example from a digest of
  the zoo's expected observations, so that it cannot be left stale.
- Whether `checker_version` should name the commit of the checker and not
  only its package version, which is `0.0.0` today and distinguishes nothing.

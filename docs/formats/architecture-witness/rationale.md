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
  here tells the two member orders apart);
- a nesting bound and a size bound that come from the caller and not from one
  record;
- whether strings are normalized, and the treatment of unpaired surrogates in
  input;
- golden vectors for the control-character escapes, which no witness can
  carry;
- where the encoder and parser live, since `xtask` is not a place a product
  crate may depend on.

### Why the rules follow RFC 8785

Member order by UTF-16 code units and the string escaping rule are taken
from RFC 8785 sections 3.2.3 and 3.2.2.2. Parley-vous uses the same member
order for its `inv` derivation. The intent is that a witness's bytes are
what an RFC 8785 implementation would write for the same value, so that a
later general profile built on RFC 8785 would not move them.

That intent is not a tested claim. No RFC 8785 implementation runs in the
repository. What is checked is narrower and is stated on the format page:
hand-written golden bytes, and `jq -cjS .` reproducing each golden witness.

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

### Control-character escapes are kept though unreachable

Every field refuses control characters, so the writer's arms for `\b`, `\t`,
`\n`, `\f`, `\r` and `\u00xx`, and the parser's matching arms, cannot be
reached by any valid `1.0.0` witness. The alternative was to remove them and
have the profile refuse those escapes outright. They are kept: the profile's
string rule then stays the whole rule of RFC 8785 and does not change shape
if a later record version admits a tab or a line feed in some field, and the
parser can tell "an escape the profile does not write" from "a character
this field does not admit", which are different refusals. The cost is code
that no fixture exercises. One private law holds it to hand-written bytes,
and the format page says that this is the only evidence.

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

### A witness is built from a policy, never from a claim

A decoded witness carries a policy digest nobody verified. If a witness could
be built from the claim inside another witness, bytes from outside could be
turned into a record that looks computed. `ArchitectureWitness::new`
therefore takes the `ArchitecturePolicy`, which computes its digest from its
own inputs, and no public function accepts a `PolicyClaim`. The claim type
itself is shared between the two origins; a separate type for a computed
claim was not needed once the constructor stopped accepting claims.

Taking the policy also lets the constructor check that every exception used
is an entry of that policy's register, field for field. A decoder cannot
check this, because the witness carries a digest of the register and not the
register.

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

### Big-endian, as Keep's other preimages are

Keep's identity preimages and store formats write integers big-endian, and
this preimage does too. A draft of this record wrote them little-endian.
That was not a considered choice: nothing depended on the order, and the
golden digests had been computed over it. A format that differs from its
neighbours for no reason is a trap for the next implementer, who would
assume Keep's usual order and get a digest that matches nothing. The order
was changed to big-endian, and every fixture rebuilt, before any witness was
emitted. After the first emission the same change would need a new domain
string.

### What the policy contains

The policy is everything that decides the verdict other than the source
being checked. The format page lists each input and each exclusion with its
reason. These were choices:

- **The crate root file is inside.** The resolver reads the module tree from
  the `mod` declarations of one file. Pointing it at another file changes
  which sources are checked at all, so it decides the verdict as much as the
  source prefix does. It was first left out and added on review.
- **The checker version is outside.** If it were inside, every release of
  the checker would produce a new digest for unchanged rules, and the digest
  would stop answering "were these two commits held to the same rules". The
  rule version is inside instead. The cost is a discipline: a change to what
  the mechanism reports that changes no other input must raise the rule
  version. Nothing enforces that today.
- **The adapter name set of the name-set law is outside.** That mechanism
  does not exist on `main`. When it lands it takes its own mechanism
  identifier, and the preimage layout for that identifier adds the name set.
  A digest is only comparable between witnesses of the same mechanism, and
  the mechanism identifier is the second field of the preimage, so the two
  layouts cannot collide.
- **A register entry's rationale is outside,** as the next section explains.

The bounds are inside because a bound turns a pass into a refusal: a tree
that resolves within 1,000 lookups and one that needs 1,001 get different
outcomes from the same rules.

The bounds are every limit under which the resolver refuses its input: the source size, the module loads, the resolution depth and lookups, the expanded segments of one `use` item, the nesting of brace groups in one `use` item, and the nesting of inline modules in one file. The last two were missing from the first three builds of the preimage, which therefore gave two rule sets that refuse different trees the same digest; review found them and they became fields 15 and 16.

### The rule version is a `u32`

The profile admits integers to 2^53 - 1. The record caps `rule_version` at
4,294,967,295 because the preimage writes it as four bytes, and a value the
witness could carry but the preimage could not would have no digest. Four
bytes is far more than a hand-raised version needs; the width was chosen to
match the preimage's other counts.

### The mechanism identifier and rule version live in a test for now

`keep.import-direction.resolver` and rule version `1` are policy inputs, but
the resolver has no use for them until it emits a witness, and a constant
with no production reader is dead code the lints refuse. They are stated in
the one law that builds the policy from the resolver's constants. Emission
(#283) moves them beside the resolver. Until then the format page's table of
mechanism identifiers is the registry, and that law is what holds the
committed digest to it.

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

### Exception entries are the register's

The architectural exception register (issue #285) gives every exception a
scope of one file and one name, an owner, a rationale, a retirement issue
and an approving decision record. A witness's `exceptions_used` items and the
policy preimage's register entries carry those fields under the register's
own names: `file`, `name`, `owner`, `retirement_issue` and `approving_adr`.
An earlier draft carried `file`, `name` and an `owner` that held an issue
number, which matched nothing; aligning with the register before any fixture
reached `main` cost a regeneration, and afterwards would have cost a record
version.

Two departures from the register's shape:

- **`file` and `name` are not nested in a `scope` object.** Nesting would
  take the record to four containers deep for one grouping that adds no
  information. The names are still the register's.
- **`rationale` is left out, of the witness and of the preimage.** It is
  free prose. In a witness it would be the only unbounded natural-language
  field, repeated in every witness that uses the entry. In the preimage it
  would move the policy digest whenever somebody reworded a sentence, though
  the rules had not changed. The durable statement of why an exception
  exists is the decision record the entry cites, and `approving_adr` carries
  its path. The register's own law requires that record to name the entry's
  file and name.

The witness bounds these fields and does not repeat the register's form
rules (a login, `owner/repo#N`, a numbered file under `docs/adr/`). The
register owns those rules and may change them; a witness that restated them
would have to change with it. The constructor instead requires each
exception used to equal an entry of the policy's register, which the
register's law has already admitted.

### Two ordering rules

Members are ordered by UTF-16 code units, because that is RFC 8785's rule
and Parley-vous's. Array items are ordered by UTF-8 bytes. The second rule
is deliberate and is not an oversight of the first:

- the array order is the record's own rule, about values, and the profile
  only says "keep the order given". RFC 8785 has no array-sorting rule to
  follow;
- UTF-8 byte order is the order of Rust's `str` comparison and of the
  `BTreeSet` the values are held in, of `LC_ALL=C sort`, and of the register,
  which sorts its entries the same way. An emitter gets it without writing a
  comparator, and a reviewer can check a fixture with standard tools;
- UTF-16 order for values would need a custom comparator at every site that
  builds a set, for no reader's benefit.

The two orders disagree only where one string holds a character above U+FFFF
at the position where the other holds one from U+E000 to U+FFFF. There, the
golden witness `escaped.witness.json` pins the array rule by bytes, and a
law refuses the same items in UTF-16 order.

### Control characters are a written set

No witness string holds U+0000 to U+001F or U+007F to U+009F. The first
implementation used `char::is_control`, and the page said "U+0000 to U+001F
and U+007F", so the page and the code disagreed about the C1 range. The
decision is to refuse C1 as well: those characters have no visible form, and
a path or a name that holds one cannot be read back by a person. The set is
written as ranges in the code and on the page so that a change to the
standard library's or Unicode's definition of a control character cannot
move the format.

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

### The witness is the `value` of a result line

Parley-vous specifies the members every line carries and lets a tool define
the rest of its result line in its own schema. It defines no member for the
result itself; `value` appears only in one example schema. Keep puts the
witness under `value` and calls the line's event `result`, following that
example. The reasons are that the canonical bytes are then one contiguous
object a reader can lift out and hash or decode, and that the record's
members cannot collide with present or future line members. No witness
member reuses a line member's name in any case, so flattening later remains
possible.

### Closed decoder, open schema

Parley-vous schemas are open so that a minor version can add an optional
member. The Keep decoder admits exactly version `1.0.0` and refuses unknown
members, because Keep refuses what it cannot prove it understands. The
published schema file follows the Parley-vous convention and stays open. A
`1.1.0` witness is therefore valid against a `1.1.0` schema and refused by
this decoder until the decoder is extended.

### The schema is checked, and its lengths are characters

The schema file exists so that a Parley-vous command can declare the record. Documentation CI validates the golden witnesses against it, inside result lines, with a pinned Draft 2020-12 validator, and a law holds every keyword it uses to the decoder's constants, so the schema cannot drift from the decoder unnoticed. Validation stays weaker than decoding, and the format page lists each difference with a fixture. JSON Schema's `maxLength` counts characters; the
decoder bounds UTF-8 bytes, because a byte bound is what limits the record's
size. The two were not reconciled by converting the schema to a looser
character count, since any character count either admits strings the decoder
refuses or refuses strings the decoder admits. The page and the schema's
description say that the decoder governs.

### The `$id`

The schema's `$id` is
`https://flyingrobots.dev/keep/schemas/keep.architecture.witness/1.0.0`,
following the pattern Parley-vous uses for its own and for tool schemas
under the same domain. It is an identifier and is not required to be served.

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
- **A JSON Schema validator in the Rust dependency graph.** A new crate for a check the decoder already makes more strictly. The validator runs instead as a pinned development tool in documentation CI, beside `markdownlint-cli2`, where it cannot affect the record or any Keep binary. The first round of this record ran no validator at all; review asked that the schema be shown to validate the golden witnesses, as #282 requires.
- **`ajv-cli` 5.0.0.** It is unmaintained and its lock graph carries a high-severity advisory through `fast-json-patch` 2.x.
- **`@jirutka/ajv-cli` 6.0.0, a maintained fork over the same `ajv`.** The previous round of this record used it. It puts third-party code between Keep and the validator, and it exits with code 1 both for a fixture the schema rejects and for a schema that does not compile, so Rust could tell the two apart only by parsing its diagnostics. Keep instead runs `ajv` through `scripts/documentation-tools/keep-witness-schema.mjs`, a small adapter permitted by the documentation-tooling exception in `AGENTS.md`: it wires Ajv to files, judges nothing, reports one line per fixture, and gives rejection, compilation failure and infrastructure failure separate exit codes that Rust types.
- **Put the commit in the policy digest.** The digest would never repeat.
- **Hash the witness's `governed_modules` and `exceptions_used` JSON as the
  digest.** It would cover only what was used, not the rules, and would hash
  serializer output.
- **Remove the control-character escapes from the writer and parser.** See
  above.
- **A distinct type for a computed policy claim.** Unneeded once no public
  constructor accepts a claim.

## Open questions

- Whether a refused check should have a record of its own, so that "the check
  could not classify this tree" is as durable as a verdict.
- Whether the rule version should be derived, for example from a digest of
  the zoo's expected observations, so that it cannot be left stale.
- Whether `checker_version` should name the commit of the checker and not
  only its package version, which is `0.0.0` today and distinguishes nothing.

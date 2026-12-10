# ADR-0014: Verification Refusal Stage

- Status: Proposed (accepted on merge)
- Date: 2026-12-05
- Owners: Keep verification, durable receipts, and conformance ledgers
- Related issue:
  [#359](https://github.com/flyingrobots/keep/issues/359)

## Context

A refused verification returns no report. On `main`,
`VerificationRefusal::Corrupt { subject, expected, observed }` in
`src/verification/refusal.rs` names the subject and two bounded
observations, but not the check that failed. `VerificationObservation`
reduces every structural failure to `Canonical` against `Refused`; the
precise cause survives only in the boxed `VerificationSource` of
`VerificationError::Refused`, which is `None` for refusals built without a
decoder cause.

The requested `VerificationDepth` does not answer the question either. Raw
ingress completes full admission before honouring a shallow request
([verification invariants](../invariants/verification/README.md)), so a
`Framing` request can refuse on a checksum or an identity. Depths also have
no order (PR #165 removed `Ord`), so "achieved depth" cannot be read as
"every depth below the failed one".

Three consumers need a typed answer:

- [#115](https://github.com/flyingrobots/keep/issues/115) requires each
  frozen mutation to yield "its exact report variant and achieved
  verification depth".
- [#349](https://github.com/flyingrobots/keep/issues/349) freezes a ledger
  column `stage` with the values `framing`, `checksum`, `identity` and
  `binding`.
- Roadmap task T-21.3 requires a durable refusal receipt to bind a "proof
  stage" ([#363](https://github.com/flyingrobots/keep/issues/363)).

This decision changes the public refusal type that receipts and the ledger
consume, so it is an ADR rather than a section of
`src/verification/rationale.md`.

## Decision

Option A. A refusal carries a typed stage.

1. A new public enum `VerificationStage` names the stage of evidence a
   refusal is about. It derives `Clone, Copy, Debug, Eq, PartialEq, Hash`
   and is `#[non_exhaustive]`. It derives neither `Ord` nor `PartialOrd`,
   and has no conversion to or from `VerificationDepth`: a stage is a
   classification of a failed check, not a position on a scale.
2. `VerificationRefusal::Corrupt` and `VerificationRefusal::Missing` gain a
   required field `stage: VerificationStage`. It is not optional: every
   construction site states which check failed.
3. `VerificationRefusal::stage(&self) -> Option<VerificationStage>` returns
   the field for `Corrupt` and `Missing`, `Some(Collection)` for
   `Ambiguous`, and `None` for `Unsupported`, which is a refusal of the
   request, not of evidence. `Ambiguous` has one producer,
   `src/adapters/retention/verification_view_collector.rs` L79–83, which
   builds it from `RetentionViewError::AttemptsExhausted`: "the heads moved
   between every collection within the attempt limit"
   (`src/adapters/retention/retention_view_collector.rs` L40–44). No
   evidence was examined and found wrong, so the stage is `Collection`, not
   an evidence stage. See "Classifying `Ambiguous`" below.
4. The stage classifies the failed check, not the subject. A refusal whose
   cause is nested under another subject (a layout decode failure refused
   as `Blob`, a root decode failure refused as `RetentionNamespace`, a
   segment or record failure refused as `PublishedCatalog`) takes the
   stage of that cause. Adapters choose it from the typed decoder cause
   with a crate-private classifier next to
   `src/adapters/verification_failure_class.rs`; where it matches a typed
   decoder enum it does so exhaustively without wildcards, so a new
   decoder variant fails to compile until it is classified. Every path
   that picks its refusal from an `io::Error` kind or downcast, or behind
   a wildcard arm, cannot have that guarantee. Today these sites are:
   - `store_admission_class` in `src/adapters/verification_failure_class.rs`;
   - the `NotFound` paths in `src/adapters/verification_ingress.rs`;
   - `admission_is_corrupt` and `root_error` in
     `src/adapters/retention/filesystem_retention_verification.rs`;
   - `src/adapters/retention/verification_observation_error.rs`;
   - the wildcard arm in
     `src/adapters/retention/verification_view_collector.rs`;
   - the partial `matches!` in `From<RetentionRootDecodeError>` in
     `src/adapters/verification_decode_error.rs`.

   Such a
   site states its stage literally at construction, and issue #360 adds a
   test that observes the stage for each one.

### Stage vocabulary

| Stage | Meaning |
| --- | --- |
| `Framing` | Magic, version, lengths, bounds, flags, reserved bytes, canonical encoding and order, trailing bytes, file kind and length, and the admission of each field's value. A fault in the encoding itself, whenever the decoder detects it: some decoders verify a checksum or digest before admitting fields. |
| `Checksum` | An integrity code over the encoded bytes disagrees with the bytes it covers. |
| `Identity` | Canonical bytes admit, but the identity they claim or that a caller requested disagrees with the identity recomputed from them. |
| `Binding` | A record or view that should select exactly one subject selects none, several, or a conflicting one; or a self-consistent record disagrees with the record that names it. Absence of a subject named directly by a publication or catalog is `Binding`. |
| `Closure` | A self-consistent, correctly bound subject names a dependency that is absent or refused in the admitted view. |
| `Collection` | The observed view moved, or could not be held consistent, while evidence was being collected. No evidence was examined and found wrong. |

The rule separating `Binding` from `Closure` for `Missing`: absence of the
requested subject itself, or of what a head, catalog or namespace selects,
is `Binding`; absence of a dependency reached by traversing an admitted
subject (a layout or chunk of a blob, a member of a root's closure) is
`Closure`.

**Precedence.** A cause that meets more than one definition takes the
first of them in this order: `Framing`, `Checksum`, `Identity`, `Binding`,
`Closure`. This is a classification rule, not a claim about the order in
which a decoder runs its checks. Decoders differ: the layout decoder
verifies its checksum before it admits the target, profile and entries
(`src/adapters/layout_record_decoder.rs` L18–37), and the retention root
decoder checks the anchor-set digest before it admits the header,
namespace and anchors (`src/adapters/retention/root_decoder.rs` L31–48).
The order ranks fault kinds from the narrowest scope to the widest: a
fault in one encoding, then in its integrity code, then in the identity
derived from it, then in the agreement between two records, then in a
dependency reached through them. The narrowest fault that explains a
refusal names the evidence that is wrong without blaming the records
around it. For example, one strict-order comparison in
`src/adapters/catalog_entry_sequence.rs` L46–55 produces both
`CatalogDecodeError::DuplicateIdentity` and `IdentityOrder`; both are a
fault in the catalog's canonical encoding, so both are `Framing`.

`Collection` is outside the order. It applies when no check found
evidence wrong because the view did not hold still. Today only
`Ambiguous` produces it. Every cause listed below appears under exactly
one stage.

### Stage by subject

What each stage means for each subject that #359 names (segment, catalog,
publication head, retention record, layout, blob), with the causes that
produce it. Because rule 4 classifies by cause, any subject that carries a
nested decoder cause can carry that cause's stage; the table does not limit
that. A cause the classifier treats as operational (allocation, host-width
and arithmetic failures, I/O other than the ones named) produces no
refusal and has no stage.

| Subject variants | Meaning of each stage, with causes |
| --- | --- |
| Segment: `SegmentInput`, `Segment` | `Framing`: header, seal, record header or length malformed, trailing record bytes. `Checksum`: seal or record checksum mismatch. `Identity`: `SegmentRecordAdmissionError::ChunkIdentityMismatch`. `Binding`: `SegmentReadError::DuplicateRecordIdentity` (one identity selects two records; nothing is recomputed), `Missing{Segment}` for a segment the catalog names but the store lacks, `CatalogAdmissionError::MissingSegment`. |
| Catalog: `PublishedCatalog`, `Catalog` | `Framing`: `CatalogDecodeError` variants other than those below, including `Generation`, `UnexpectedPredecessor`, `MissingPredecessor`, `DuplicateIdentity` and `IdentityOrder`; `CatalogRestartError::{NotRegular, Length}`; store namespace or format-marker `InvalidData`, including `FilesystemNamespaceRefusal::WrongKind`. `Checksum`: `CatalogDecodeError::ChecksumMismatch`. `Identity`: `CatalogDecodeError::DigestMismatch`. `Binding`: `CatalogRestartError::{Snapshot, CatalogCoordinate, SegmentCoordinate}` (the head or name selects one coordinate and the verified content has another); `CatalogAdmissionError::{SegmentCountOutOfBounds, DuplicateSegment, UnreferencedSegment, LocationNotTopLevel, RecordIdentityMismatch, RecordChecksumMismatch}`. Nested segment causes keep their own stage. |
| Publication head: `PublishedCatalog`, `PublishedView` | `Framing`: every `PublicationHeadDecodeError` except `ChecksumMismatch`; the retention head and manifest decode causes nested in `HeadRefused` and `ManifestRefused` other than those below; `RetentionCurrentStateRefusal::{RecordKindOrLength, RecordTrailingBytes}`. `Checksum`: `PublicationHeadDecodeError::ChecksumMismatch`, `RetentionHeadDecodeError::ChecksumMismatch`, `RetentionManifestDecodeError::ChecksumMismatch`. `Identity`: `RetentionManifestDecodeError::{EntrySetDigestMismatch, ManifestDigestMismatch}`. `Binding`: `Missing{PublishedCatalog}`; `Missing{PublishedView}` from `ManifestAbsent` or `CatalogAbsent`; `RetentionCurrentStateRefusal::{ManifestDisagreed, HeadPredecessorDisagreed, CatalogChanged}`. `CatalogHeadRefused` and `CatalogRefused` take the stage of their nested catalog decode cause. `Collection`: `Ambiguous`. |
| Retention record: `RetentionRootInput`, `RetentionRoot`, `RetentionNamespace` | `Framing`: `RetentionRootDecodeError` variants other than those below, including `Generation`, `Namespace`, `Profile`, `BlobId`, `LayoutId`, `NonCanonicalAnchorOrder` and `Semantic`; `RetentionSelectedRootRefusal::Length`; `ExactRecordRefusal::{LengthOverflow, KindOrLength, KindLengthOrIdentity, TrailingBytes}`; `FilesystemNamespaceRefusal::WrongKind`. `Checksum`: `RetentionRootDecodeError::ChecksumMismatch`. `Identity`: `RetentionRootDecodeError::{AnchorSetDigestMismatch, RootDigestMismatch}`; `RetentionClosureVerificationError::{BlobIdentityMismatch, ProfileBoundaryMismatch}`. `Binding`: `Missing{RetentionNamespace}`, including `RetentionSelectedRootRefusal::Absent`; `RetentionSelectedRootRefusal::Namespace` (the namespace selects a root that authenticates as another namespace); `RetentionSelectedRootRefusal::Coordinate` (the selected generation and digest disagree with the authenticated root); `RetentionClosureVerificationError::AnchorTargetMismatch`. `Closure`: `Missing` for a closure `MissingMember`. The three closure mismatches are explained below. `RetentionClosureVerificationError::LayoutDecode` takes the stage of its nested `LayoutDecodeError`, by rule 4. |
| Layout: `LayoutInput`, `Layout` | `Framing`: `LayoutDecodeError` variants other than those below, including `BlobId` (a noncanonical embedded coordinate), `StorageProfile`, `ZeroChunkLength` and `Validation`. `Checksum`: `ChecksumMismatch`. `Identity`: `LayoutIdentity`. `Closure`: `Missing{Layout}` from a closure `MissingMember`, including a blob's own layout. |
| Blob: `Blob`, `Chunk` | `Identity`: profile replay or logical hash disagrees with `BlobId`. `Binding`: `Missing{Blob}`, the blob absent from the catalog. `Closure`: `Missing{Chunk}` from a closure `MissingMember`. Nested layout causes keep their own stage. |

Reasons for the cells most likely to be read two ways:

- `CatalogAdmissionError::RecordChecksumMismatch` is `Binding`, not
  `Checksum`. Its observed value is the selected record's verified
  checksum (`src/adapters/catalog_admission.rs` L118–122), so the record is
  self-consistent; it disagrees with the catalog entry that names it.
- The retention namespace mismatch has one check,
  `src/adapters/retention/filesystem_retention_verification.rs` L87–98,
  which raises `RetentionSelectedRootRefusal::Namespace`. It compares the
  namespace that selected the root with the namespace authenticated from
  the root, which is a selection, not a recomputed identity, so it is
  `Binding` only.
- `SegmentRecordAdmissionError::PayloadLengthMismatch` is absent from the
  table because no verification path reaches it. It is raised only by
  `validate_payload_length` (`src/adapters/segment_record_admission.rs`
  L70–84), called only from `prepare` (L53–68), which serves the write-side
  constructors `from_chunk` and `from_layout` (L26–42). Verification admits
  a decoded record through `admit` (L11–24), which never calls `prepare`.
  Its arm in `src/adapters/verification_failure_class.rs` L67 exists for
  exhaustiveness. If a future read path reaches it, it is `Framing`.

- The three closure mismatches built by `closure` in
  `src/adapters/verification_admission.rs` L22–43 meet the `Closure`
  definition only loosely ("a dependency refused"), and each meets an
  earlier definition exactly, so precedence places them there.
  `AnchorTargetMismatch` is `Binding`: the anchor names one blob and the
  self-consistent layout it selects names another
  (`src/adapters/retention/closure_error.rs` L45). `BlobIdentityMismatch`
  and `ProfileBoundaryMismatch` are `Identity`: the blob identity or the
  chunk boundaries are recomputed from the content and disagree with what
  the anchor or layout claims (`closure_error.rs` L68 and L85–93). This
  matches the blob row's "profile replay or logical hash disagrees with
  `BlobId`". `Closure` keeps the absent members.
- `RetentionCurrentStateRefusal::CatalogChanged` is `Binding`, not
  `Collection`. Its only producer
  (`src/adapters/retention/filesystem_retention_catalog.rs` L69–87) opens
  the pool entry named by the head's generation and digest, decodes it, and
  refuses when the decoded generation or digest differs. That is a named
  record that disagrees with its name, not a view that moved. The
  published-view causes built in
  `src/adapters/retention/verification_observation_error.rs` L22–24 and
  L59–69 are each placed in the publication-head row. The motion causes
  `CommittedRootChanged` and `PredecessorRootChanged` map to no refusal
  (L25–58), so they need no stage.
- `CatalogRestartError::{Snapshot, CatalogCoordinate, SegmentCoordinate}`
  share `Binding`. `Snapshot` wraps `CatalogSnapshotError::{Generation,
  CatalogLength, CatalogDigest}`, where the head names one value and the
  verified catalog has another (`src/adapters/catalog_snapshot_error.rs`
  L8–31). `CatalogCoordinate` is the same disagreement, and
  `SegmentCoordinate` is a verified segment digest that disagrees with its
  selected name (`src/adapters/catalog_restart_error.rs` L105–128).
- Three causes are left out because no verification path reaches them.
  `ExactRecordRefusal::Bytes` and `RemainedVisible` come only from
  `verify_named` and `require_absent`
  (`src/adapters/filesystem_exact_record.rs` L200–224). Only staging,
  recovery, initialization and catalog publication call those. The
  verified root read uses `read_exact_optional`
  (`src/adapters/retention/filesystem_retention_snapshot.rs` L271).
  `RetentionRootDecodeError::PrefixByteMismatch` comes only from
  interrupted-stage admission (`root_integrity::verify_prefix` and
  `stage_prefix_admission.rs`, reached from
  `recovery_stage_assessment.rs`). `AdmittedRetentionRoot::decode` does not
  produce it.

An empty cell means that no producer of that stage exists for that subject
at this decision's head: a blob's own `Framing` and `Checksum` arrive only
through nested layout causes, a publication head claims no recomputed
identity and names no dependency, and a layout selects nothing. A change
that adds such a producer adds the cell in the same change.

Issue #360 tests one refusal per row and stage above, and adds "not used"
assertions: for each subject, a test that the stages missing from its row
are not produced by its current producers. Where a cell and a decoder
variant disagree, the vocabulary, the precedence rule and rule 4 govern,
and the cell is corrected in the same change.

### Classifying `Ambiguous` and the `Collection` stage

`Ambiguous` gets its own stage, `Collection`, because it reports that a
consistent view could not be collected, not that any evidence failed a
check. Two alternatives were rejected:

- **Classify it as `Binding`.** Rejected: nothing was examined, so
  `Binding` would record a binding failure where the store only moved.
  Once #363 and #365 freeze receipts, that false stage would become
  durable.
- **Return no stage (`None`) for it.** Rejected: Keep reserves `Option`
  for normal absence. `None` already means "a refusal of the request"
  (`Unsupported`), and a second meaning would make absence an implicit
  signal that every consumer must decode by variant.

`Collection` is defined by its meaning, not as an alias for `Ambiguous`.
It covers any refusal that says the observed view moved, or could not be
held consistent, while evidence was being collected. A later refusal of
that kind, for example from published-view observation, then joins an
existing stage. It does not force a new receipt version after #365. Today
`Ambiguous` is its only producer: the one published-view cause that
sounds like motion, `CatalogChanged`, is a name-versus-content
disagreement, as explained above.

### Ledger mapping

The #349 ledger `stage` column maps value by value:

| Ledger value | `VerificationStage` |
| --- | --- |
| `framing` | `Framing` |
| `checksum` | `Checksum` |
| `identity` | `Identity` |
| `binding` | `Binding` |

`Closure` and `Collection` have no ledger value yet: byte mutations of one
record cannot remove a dependency or move the store between collections. A
ledger row that needs one adds its value (`closure`, `collection`) under a
new ledger schema version. #349 states that a later stage mapping is "a
README and column-value change under a new schema version".

### Achieved depth for a refused mutation

For #115, a mutation that produces no report has achieved no verification
depth. A refusal certifies nothing about its subject, and with no order
between depths there is no "everything below" to claim. The mutation test
asserts the exact refusal variant, its subject, its `stage()`, the failure
class (corrupt or operational), and the typed `VerificationSource` cause.
"Achieved depth" applies only to mutations that still yield a report.

## Alternatives considered

- **B, a classifier from `VerificationSource` to a stage, refusal
  unchanged.** Rejected: a refusal with `source: None` has no stage, and
  every consumer, including the receipt encoder, would have to call the
  classifier and handle that gap.
- **C, a ledger-only stage and no API change.** Rejected: receipts would
  have no stage to bind, dropping T-21.3's "proof stage" requirement.
- **Reuse `VerificationDepth` as the stage.** Rejected: it invites the
  ordinal reading PR #165 removed, and it has no value for a binding or
  closure failure on a raw input.

## Consequences

- `VerificationRefusal` is `#[non_exhaustive]`, but its variants' fields
  are not: every construction and every exhaustive field pattern of
  `Corrupt` and `Missing` changes. The crate is unreleased, so no
  compatibility shim is added.
- `VerificationObservation` is unchanged; `expected` and `observed` still
  carry bounded coordinates, and the typed cause stays the authority for
  detail.
- [#360](https://github.com/flyingrobots/keep/issues/360) implements the
  enum, the field, `stage()`, the classifier and the "not used" assertions.
- [#363](https://github.com/flyingrobots/keep/issues/363) encodes the stage
  as an explicit tag in the receipt format; the tag values belong to that
  format, not to Rust discriminants. Once
  [#365](https://github.com/flyingrobots/keep/issues/365) freezes a receipt
  version, changing this vocabulary needs a new receipt version.
- [#364](https://github.com/flyingrobots/keep/issues/364) and later issues
  read the stage only through `stage()` or the receipt tag, never from
  `Display` text.
- `SnapshotBinding` stays unsupported and gets no stage until its protocol
  exists.

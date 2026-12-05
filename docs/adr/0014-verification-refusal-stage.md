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
   the field for `Corrupt` and `Missing`, `Some(Binding)` for `Ambiguous`,
   and `None` for `Unsupported`, which is a refusal of the request, not of
   evidence.
4. Adapters choose the stage from the typed decoder cause with a
   crate-private classifier next to
   `src/adapters/verification_failure_class.rs`. It matches decoder enums
   exhaustively without wildcards, so a new decoder variant fails to
   compile until it is classified. Two existing paths are not variant
   matches today and are named exceptions: `store_admission_class`
   decides on `io::ErrorKind` behind a guard and ends in `_`, and the
   `Missing` paths in `src/adapters/verification_ingress.rs` are chosen
   from `NotFound` at run time. Those construction sites state their stage
   literally (the table below fixes it), and #360 tests each one.

### Stage vocabulary

| Stage | Meaning |
| --- | --- |
| `Framing` | Magic, version, lengths, bounds, flags, reserved bytes, canonical encoding, trailing bytes, file kind and length. Fails before any checksum is trusted. |
| `Checksum` | An integrity code over the encoded bytes disagrees with the bytes it covers. |
| `Identity` | Canonical bytes admit, but the identity they claim or that a caller requested disagrees with the identity recomputed from them. |
| `Binding` | A record or view that should select exactly one subject selects none, several, or a conflicting one; or a self-consistent record disagrees with the record that names it. Absence of a subject named directly by a publication or catalog is `Binding`. |
| `Closure` | A self-consistent, correctly bound subject names a dependency that is absent or refused in the admitted view. |

The rule separating `Binding` from `Closure` for `Missing`: absence of the
requested subject itself, or of what a head, catalog or namespace selects,
is `Binding`; absence of a dependency reached by traversing an admitted
subject (a chunk of a layout, an anchor of a root) is `Closure`.

Per `VerificationSubject` variant (the six subjects named by #359 are
covered by these rows: segment, catalog, publication head as
`PublishedCatalog` and `PublishedView`, retention record, layout, blob):

| Subject | Stages and the refusals that produce them |
| --- | --- |
| `SegmentInput`, `Segment` | `Framing`: header, seal, record header or record length malformed, trailing record bytes, `CatalogRestartError::{NotRegular, Length}`. `Checksum`: seal or record checksum mismatch. `Identity`: `SegmentRecordAdmissionError::{ChunkIdentityMismatch, PayloadLengthMismatch}`, `SegmentReadError::DuplicateRecordIdentity`. `Binding`: `Missing` for a segment file not found, `CatalogAdmissionError::{MissingSegment, RecordIdentityMismatch, RecordChecksumMismatch}`. |
| `Chunk` | `Closure`: `Missing` from closure `MissingMember`. |
| `LayoutInput`, `Layout` | `Framing`: every `LayoutDecodeError` corrupt variant not listed below. `Checksum`: `ChecksumMismatch`. `Identity`: `LayoutIdentity`, `BlobId`. |
| `PublishedCatalog`, `Catalog` | `Framing`: catalog or head bytes malformed, `CatalogRestartError::Snapshot`, store namespace or format-marker `InvalidData`. `Checksum`: head or catalog checksum mismatch. `Identity`: `CatalogDecodeError::DigestMismatch`, `CatalogRestartError::CatalogCoordinate`. `Binding`: `Missing{PublishedCatalog}`, `CatalogAdmissionError::{SegmentCountOutOfBounds, DuplicateSegment, UnreferencedSegment, LocationNotTopLevel}`, `SegmentCoordinate`. |
| `PublishedView` | `Binding`: `Missing{PublishedView}` and every `Ambiguous`. |
| `RetentionRootInput`, `RetentionRoot` | `Framing`: root bytes malformed. `Checksum`: root checksum mismatch. `Identity`: root digest, namespace or generation disagrees with the request. `Closure`: an anchor absent or refused in the catalog. |
| `RetentionNamespace` | `Binding`: `Missing{RetentionNamespace}`, or the namespace selects a conflicting root. |
| `Blob` | `Identity`: profile replay or logical hash disagrees with `BlobId`. `Binding`: `Missing{Blob}`, the blob absent from the catalog. |

Stages not listed for a subject are never constructed for it; a test for
issue #360 asserts this per subject. Where this table and a decoder variant
disagree in #360, the variant's position in the stage vocabulary above
governs and this table is corrected in the same change.

### Ledger mapping

The #349 ledger `stage` column maps value by value:

| Ledger value | `VerificationStage` |
| --- | --- |
| `framing` | `Framing` |
| `checksum` | `Checksum` |
| `identity` | `Identity` |
| `binding` | `Binding` |

`Closure` has no ledger value yet: byte mutations of one record cannot
remove a dependency. A ledger row that needs it adds the value `closure`
under a new ledger schema version, as #349 already permits.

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

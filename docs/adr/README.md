# Architecture Decision Records

This directory holds ADRs: decision records for changes that cut across
multiple subsystems, or that predate a colocated home for them. See
`docs/Rust Standards.md` §16.5 and `docs/Documentation Standards.md` §3.10
for the full rule.

An ADR is a protocol commitment, not proof that its implementation has
shipped. Executable evidence and the changelog establish implementation
maturity.

Most governed decisions do **not** belong here. A decision scoped to one
format, invariant, or architecture page belongs in that page's colocated
`rationale.md` instead. Default to a rationale note; reach for an ADR only
when the decision genuinely does not belong to one page.

## Naming

Every ADR filename MUST carry a descriptive slug after its number:

```text
0004-hexagonal-boundary-architecture.md
```

Never a bare number (`0004.md`) and never a slug with no number
(`hexagonal-boundary-architecture.md`). The number gives a stable
chronological reference; the slug lets this directory be scanned by name
alone, without opening every file to see what it's about.

## Contents

Each ADR follows the template established by ADR-0001–0003:

```text
# ADR-NNNN: Title Case Name

- Status: ...
- Date: ...
- Owners: ...
- Related issue: ... (or: none — explain why)
- Depends on: ... (omit if there is no dependency)

## Context
## Decision
## Alternatives considered
## Consequences
```

Every ADR states the decision, the alternatives considered and why they
were rejected, and the invariant, format, durability, recovery, GC,
encryption, concurrency, or public-API surface it governs.

## Index

- [ADR-0001: Exact logical byte identity](0001-exact-logical-byte-identity.md)
- [ADR-0002: Separate identity from physical storage](0002-separate-identity-from-physical-storage.md)
- [ADR-0003: Deterministic content-defined chunking profiles](0003-deterministic-content-defined-chunking-profiles.md)
- [ADR-0004: Hexagonal boundary architecture](0004-hexagonal-boundary-architecture.md)
- [ADR-0005: Durable segment store protocol](0005-durable-segment-store-protocol.md)
- [ADR-0006: Descriptor-bound child working directory](0006-descriptor-bound-child-working-directory.md)
- [ADR-0007: Terminal signal process-group guard](0007-terminal-signal-process-group-guard.md)
- [ADR-0008: Deadline-bounded reader retirement](0008-deadline-bounded-reader-retirement.md)
- [ADR-0009: Retention roots, release, and GC liveness](0009-retention-roots-release-and-gc-liveness.md)
- [ADR-0010: One current storage format](0010-one-storage-format.md)
- [ADR-0011: The reference store is an adapter](0011-reference-store-is-an-adapter.md)
- [ADR-0012: Compiler-enforced import direction](0012-compiler-enforced-import-direction.md)
- [ADR-0013: Canonical layout format layer](0013-canonical-layout-format-layer.md)
- [ADR-0014: Verification refusal stage](0014-verification-refusal-stage.md)
- [ADR-0015: Segmented admitted layout entries](0015-segmented-admitted-layout-entries.md)
- [Filesystem platform adapters](filesystem-platform-adapters.md)
- [Preserve typed storage refusals](preserve-typed-storage-refusals.md)

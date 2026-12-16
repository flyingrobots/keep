# Dependency Admission: foldhash 0.2.0 (Zlib licence)

- Status: Accepted as a transitive tooling dependency of `xtask` only
- Updated: 2026-12-05
- Owner: Keep repository verification
- Enforced by: the `foldhash@0.2.0` exception in [`deny.toml`](../../deny.toml) and the CI step `cargo deny --workspace check`

## Admitted use

`foldhash` 0.2.0 declares only the `Zlib` licence, which the global allowlist (`Apache-2.0`) does not contain. Applying the policy check to every workspace member (#378) reported it. `deny.toml` now admits that exact package, version and licence and nothing else; the global allowlist is unchanged.

`foldhash` is reached only through `xtask`'s `repository-tasks` feature: `yaml-rust2` 0.13.2 -> `hashlink` 0.12.2 -> `hashbrown` 0.17.1 -> `foldhash` 0.2.0. It is absent from the `keep` library's graph, public API, durable formats and content identities. The graph is recorded in [yaml-rust2-0.13.0.md](yaml-rust2-0.13.0.md).

## Why an exception and not a removal

`foldhash` is a hasher inside `hashbrown`'s `default-hasher` feature, which `hashlink` enables. Removing it means replacing `yaml-rust2`, which this repository admitted for structural workflow parsing. That costs more than a scoped licence exception for a permissive licence (OSI approved, FSF free) on a tooling-only package.

## Other findings from the workspace check

- `CONTRIBUTING.md` and `docs/Rust Standards.md` list the gate as `cargo deny --workspace check`.
- Wildcard path dependencies on `keep` and `repository-process-spawn` (in `xtask`) and on `keep` (in `keep-benchmark`) now name `version = "=0.0.0"`, the workspace members' own version. `wildcards = "deny"` is unchanged.
- The `libfuzzer-sys@0.4.13` exception is not encountered by the workspace check, because that crate lives in the separate fuzz workspace, and the `foldhash@0.2.0` exception is not encountered by the fuzz check, which does not build `xtask`. Both checks use the same `deny.toml`, which sets `unused-license-exception = "allow"` so that neither reports the other's exception (#424). Each exception names an exact version, so a version change still fails the license check.

## Reopen conditions

Reopen this admission if `foldhash`'s version or licence changes, if it becomes reachable from the `keep` library, or if `xtask` stops depending on `yaml-rust2`; remove the exception when the last holds.

# Tool Admission: CI-installed executables

- Status: Accepted for the `quality` and `dependency-policy` CI jobs only
- Updated: 2026-12-05
- Owner: Keep repository verification
- Enforced by: [the tool-install contract](../../xtask/src/documentation_integrity/workflow_contract/tool_install.rs)

## Admitted use

Two CI jobs install executables that Keep does not build. This record names each one, where its bytes come from, and what checks them. The contract below requires both jobs to select `ubuntu-latest` and to carry no permission grant of their own, so the workflow's `contents: read` is their only grant. The tools do not enter the Rust dependency graph, production binaries, public APIs, durable formats, or content identity.

| Job | Tool | Version | Installed by | Source of the bytes | Integrity check |
| --- | --- | --- | --- | --- | --- |
| `quality` | `b3sum` | 1.8.5 | `taiki-e/install-action`, falling back to `cargo-binstall` | QuickInstall, a third party that builds crates.io releases | `cargo-binstall` reports a verified signature, whose trust root is unreviewed; no digest in this repository |
| `quality` | `strace` | Runner image's version (6.19 when observed) | `apt-get` | Runner image, or the Ubuntu archive | apt's archive signatures; no version pin |
| `dependency-policy` | `cargo-deny` | 0.18.9 | `taiki-e/install-action` | `EmbarkStudios/cargo-deny` GitHub release | SHA-256 from the action's manifest |
| `dependency-policy` | `cargo-audit` | 0.22.0 | `taiki-e/install-action` | `rustsec/rustsec` GitHub release | SHA-256 from the action's manifest |

Both jobs use `taiki-e/install-action` at commit `893d6ee8d714b6c7dfe2bcd94e5759e9a7958a7e` (v2.90.10). The commit is immutable, so it fixes the installer script, the per-tool manifests, and the SHA-256 digests those manifests hold.

## How `b3sum` is installed

`b3sum` is the independent BLAKE3 witness behind `xtask/src/external_digest.rs`. The conformance checks compare its digests with committed vectors and with the in-process `blake3` crate.

The pinned action has no manifest for `b3sum`, so the install takes four steps:

1. The action reports that it does not support `b3sum@1.8.5` and falls back to `cargo-binstall`, because its `fallback` input defaults to `cargo-binstall`.
2. The action installs the `cargo-binstall` release its manifest calls latest, 1.28.0 at this pin, from the `cargo-bins/cargo-binstall` GitHub release. It verifies the archive against the SHA-256 in that manifest.
3. `cargo-binstall` resolves the exact requirement `b3sum@=1.8.5` and downloads `b3sum-1.8.5-x86_64-unknown-linux-gnu.tar.gz` from QuickInstall.
4. `cargo-binstall` reports a verified signature for that package and installs the binary.

These steps were read from the `Rust quality gates` job log of CI run 47488704613 on `main`, and the manifests were read from the action repository at the pinned commit.

### What is pinned and what is not

- **Pinned by this repository:** the action commit, the `b3sum` version, and, through the action's manifest, the `cargo-binstall` version and archive digest.
- **Not pinned by this repository:** the digest of the `b3sum` archive. Its integrity rests on the QuickInstall signature as `cargo-binstall` 1.28.0 checks it. Which key `cargo-binstall` trusts, and how QuickInstall builds the binary, were not reviewed.

### Why this source is accepted

A substituted binary that computes different digests cannot pass: every digest it returns is compared with a committed vector or with the `blake3` crate, and a mismatch refuses. The remaining exposure is code execution on the runner. The contract holds two bounds on it: the job runs on `ubuntu-latest`, and its only permission grant is the workflow's `contents: read`, which the documentation-job contract requires. The contract does not hold a third bound: it checks the pin of each checkout in these jobs but not its `persist-credentials` input, and it does not review the jobs' other `run` steps (see [Limits](#limits)).

The version is pinned for reproducibility, not for trust in a build. The conformance guides ask for `b3sum` 1.8.5 "or a compatible implementation", and `external_digest.rs` does not check the reported version. That is unchanged.

## What the contract enforces

`cargo xtask documentation-integrity-check` refuses `.github/workflows/ci.yml` unless, in both jobs:

- every action is the pinned checkout or the pinned `taiki-e/install-action` commit;
- the install step runs exactly once, has only the fields `name`, `uses` and `with`, and its only input is `tool` with the exact list above, so `checksum` and `fallback` keep their defaults;
- the job selects `runs-on: ubuntu-latest`;
- the job sets no `if`, `permissions`, `continue-on-error`, `env`, `defaults` or `container`;
- a `run` command that contains the word `install` is the reviewed `strace` command, in a step whose only fields are `name` and `run`.

A changed pin, tool input or runner, and a refused job key, report the field with its expected and observed values. A job-level `if`, `permissions` or `continue-on-error` is such a key; `env`, `defaults` and `container` are refused by one rule that names the job and not the key. The mutation laws are in `workflow_contract/tool_install_mutations.rs` and the directory beside it.

### What makes the installs run

The table above describes installs that happen only if the job and its install steps run. The contract holds three conditions for that, and no more:

- **Triggers.** The `documentation` job's contract, which reads the same workflow, requires the triggers to be exactly a push to `main` and every pull request.
- **No job condition.** Neither job may carry a job-level `if`, whatever its value. The contract does not evaluate expressions, so `if: true` is refused as `if: false` is.
- **No step condition on a reviewed install.** The install-action step admits only `name`, `uses` and `with`, and the reviewed `strace` step only `name` and `run`, so an `if` on either is refused.

The contract does not hold the other ways GitHub can skip or stop a job; [Limits](#limits) lists them.

### Limits

- The contract reads the workflow text. It cannot see what the action downloads at run time, so a change in QuickInstall's content for the same version is not detected here.
- The `install` rule is a word match on each `run` body. Every other `run` step of these two jobs is unreviewed, unlike the `documentation` job's. Such a step can fetch an executable without the word `install`, for example with `curl`; replace an installed tool, for example by writing over `~/.cargo/bin/b3sum`; or write to `$GITHUB_ENV` or `$GITHUB_PATH` and so change what later steps run. The contract detects none of these.
- Only a step that the `install` rule matches has its fields restricted. An unreviewed `run` step may set `shell`, `env`, `if` or `continue-on-error`.
- The checkout step's inputs and other fields in these jobs are not checked, only its pin. A checkout step may carry an `if`.
- Among job-level keys, `if` is the only skip the contract refuses. A `needs` on a job that fails or is skipped, a job-level `timeout-minutes`, and the workflow's `concurrency` group, which cancels a run in progress when a newer one starts, can each stop a covered job before its installs or checks finish. The contract reads none of them.
- `strace` has no version pin. The observed run found 6.19 already present in the runner image.
- The `macos` job installs no tool. The `fuzz-smoke` job is excluded: its `cargo-fuzz` and nightly toolchain versions come from `fuzz/campaign.env`, and this contract does not read that job. That job builds `cargo-fuzz` from source with its published lockfile; [the `cargo-fuzz` Rustix advisory finding](cargo-fuzz-rustix-xattr-advisory.md) records what that lockfile resolves.

## Alternatives considered

- **Install `b3sum` from the upstream BLAKE3 release with a digest pinned here.** The 1.8.5 release publishes `b3sum_linux_x64_bin`, and GitHub reports its SHA-256 as `f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4`. This removes QuickInstall and `cargo-binstall` from the path and is the stronger design. It changes the CI workflow and adds an installer, so it is left as a follow-up to this record: [issue #241](https://github.com/flyingrobots/keep/issues/241).
- **Build `b3sum` with `cargo install --locked`.** This trusts crates.io sources instead of a prebuilt binary, at the cost of compiling on every run and of a second lock graph that `cargo audit` does not cover.
- **Set `fallback: none`.** The install would fail, because the pinned action has no `b3sum` manifest.
- **Pin every `run` step of both jobs,** as the `documentation` job does. Each CI edit would then need a matching contract edit, for steps that install nothing.

## Failure and recovery

A refused workflow fails the `documentation` job before any tool output is admitted. A failed install fails its own job. Neither leaves state behind; the next run starts on a fresh runner.

An automated update of `taiki-e/install-action` now fails the contract until the pin in `tool_install.rs` and this record are updated together. That is the intended review point.

## Review triggers

Repeat this review when any of these changes:

- the `taiki-e/install-action` commit, which can change the `cargo-binstall` version or add a `b3sum` manifest;
- a tool, a tool version, or an install-action input;
- the source or the integrity check of the `b3sum` binary;
- a tool-install job changes its runner, or gains `if`, `permissions`, `continue-on-error`, `env`, `defaults`, a container, or a new action;
- a tool-install job gains `needs` or `timeout-minutes`, or the workflow's `concurrency` setting changes, because the contract does not read them and each can keep the installs and checks from running;
- a `run` step is added to or changed in either job, because the contract reviews only bodies containing `install`: check by hand that it fetches or replaces no executable and writes neither `$GITHUB_ENV` nor `$GITHUB_PATH`;
- a CI-installed tool crosses into production code, a public API, or a durable format.

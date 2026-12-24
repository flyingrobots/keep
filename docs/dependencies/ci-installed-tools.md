# Tool Admission: CI-installed executables

- Status: Accepted for the `quality`, `debug-tests`, `release-tests`, `dependency-policy` and `filesystem-campaigns` CI jobs only
- Updated: 2026-12-23
- Owner: Keep repository verification
- Enforced by: [the tool-install contract](../../xtask/src/documentation_integrity/workflow_contract/tool_install.rs)

## Admitted use

Five CI jobs install executables that Keep does not build. This record names each one, where its bytes come from, and what checks them. The contract below requires all five jobs to select `ubuntu-latest` and to carry no permission grant of their own, so the workflow's `contents: read` is their only grant. The tools do not enter the Rust dependency graph, production binaries, public APIs, durable formats, or content identity.

| Job | Tool | Version | Installed by | Source of the bytes | Integrity check |
| --- | --- | --- | --- | --- | --- |
| `quality`, `debug-tests`, `release-tests` | `b3sum` | 1.8.5 | A reviewed `run` step: `curl`, `sha256sum --check`, `install` | `BLAKE3-team/BLAKE3` GitHub release asset `b3sum_linux_x64_bin` | SHA-256 `f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4`, held in `ci.yml` and in the contract, checked before the binary is installed |
| `debug-tests`, `release-tests` | `strace` | Runner image's version (6.19 when observed) | `apt-get` | Runner image, or the Ubuntu archive | apt's archive signatures; no version pin |
| `filesystem-campaigns` | `mkfs.btrfs` (`btrfs-progs`) | The Ubuntu archive's version for the runner image | `apt-get` | Runner image, or the Ubuntu archive | apt's archive signatures; no version pin |
| `dependency-policy` | `cargo-deny` | 0.18.9 | `taiki-e/install-action` | `EmbarkStudios/cargo-deny` GitHub release | SHA-256 from the action's manifest |
| `dependency-policy` | `cargo-audit` | 0.22.0 | `taiki-e/install-action` | `rustsec/rustsec` GitHub release | SHA-256 from the action's manifest |

The `dependency-policy` job uses `taiki-e/install-action` at commit `ddbdb3c12fbe943b2930a6348dda5ca57d70454f` (v2.90.18). The commit is immutable, so it fixes the installer script, the per-tool manifests, and the SHA-256 digests those manifests hold.

## How `b3sum` is installed

`b3sum` is the independent BLAKE3 witness behind `xtask/src/external_digest.rs`. The conformance checks compare its digests with committed vectors and with the in-process `blake3` crate.

Each of the `quality`, `debug-tests` and `release-tests` jobs installs it with one reviewed `run` step, in four commands:

1. `curl` fetches `https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin` over HTTPS, TLS 1.2 or newer, and fails on an HTTP error.
2. `sha256sum --check --strict` compares the file with the SHA-256 written in the step. A mismatch fails the step, and so the job, before the file is installed or run.
3. `sudo install --mode 0755` places the file at `/usr/local/bin/b3sum`.
4. `b3sum --version` runs the installed binary once, so a binary the runner cannot execute fails here.

The digest is `f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4`. I computed it locally from the downloaded asset (1,550,832 bytes, a static x86-64 ELF). GitHub's release metadata reports the same SHA-256 for that asset.

### What is pinned and what is not

- **Pinned by this repository:** the version, the asset URL and the SHA-256 of the binary, in `.github/workflows/ci.yml` and in the contract. Which bytes run is therefore decided here, not by the host that serves them.
- **Not reviewed:** how the BLAKE3 project built that binary. The digest proves that the bytes are the ones reviewed, not that the project's build is sound.

### How to update the version or digest

1. Pick the release and the asset for `ubuntu-latest`'s architecture (`b3sum_linux_x64_bin`).
2. Download the asset yourself and compute `sha256sum` on it. Compare with the digest GitHub reports for the asset (`gh release view <tag> --repo BLAKE3-team/BLAKE3 --json assets`).
3. Change the version, URL and digest together in `ci.yml`, in `B3SUM_INSTALL_COMMAND` in `tool_install.rs`, and in the fixtures under `tool_install_mutations.rs`. The contract refuses a workflow whose step differs from the constant, so a change in only one place fails the `documentation` job.
4. Update this record.

### Why this source is accepted

A substituted binary that computes different digests cannot pass: every digest it returns is compared with a committed vector or with the `blake3` crate, and a mismatch refuses. The remaining exposure is code execution on the runner. The contract holds two bounds on it: the job runs on `ubuntu-latest`, and its only permission grant is the workflow's `contents: read`, which the documentation-job contract requires. The contract does not hold a third bound: it checks the pin of each checkout in these jobs but not its `persist-credentials` input, and it does not review the jobs' other `run` steps (see [Limits](#limits)).

The version is pinned so the digest names one release, not for trust in a build. The conformance guides ask for `b3sum` 1.8.5 "or a compatible implementation", and `external_digest.rs` does not check the reported version. That is unchanged.

## What the contract enforces

`cargo xtask documentation-integrity-check` refuses `.github/workflows/ci.yml` unless, in all five jobs:

- every action is the pinned checkout, the reviewed build cache of [the `actions/cache` admission](actions-cache-6.1.0.md), or, in `dependency-policy` only, the pinned `taiki-e/install-action` commit;
- in `dependency-policy`, the install step runs exactly once, has only the fields `name`, `uses` and `with`, and its only input is `tool` with the exact list above, so `checksum` and `fallback` keep their defaults;
- in `quality`, `debug-tests` and `release-tests`, the `b3sum` install step runs exactly once, as the reviewed command above and nothing else: a changed digest, URL, version or command, a missing or repeated step, or an install action in that job is refused;
- the job selects `runs-on: ubuntu-latest`;
- the job's only keys are `name`, `runs-on` and `steps`, which are the keys the committed jobs use;
- a `run` command that contains the word `install` is the reviewed `strace`, `b3sum` or `btrfs-progs` command, in a step whose only fields are `name` and `run`.

The job-key rule is an allowlist. A key outside it is refused whatever it does, so the contract does not depend on knowing every key GitHub accepts. Three refusals report differently:

| Job key | Refusal reports |
| --- | --- |
| `if`, `permissions`, `continue-on-error` | The key as `jobs.<job>.<key>`, expected `absent`, and the observed value. |
| `env`, `defaults`, `container` | The job, under "tool install job does not override step execution". The key is not named. |
| Any other key outside the three, such as `needs`, `concurrency`, `environment`, `strategy` or `timeout-minutes` | The key as `jobs.<job>.<key>`, under "tool install job keys are exactly name, runs-on and steps". |

A changed pin, tool input or runner reports the field with its expected and observed values. The mutation laws are in `workflow_contract/tool_install_mutations.rs` and the directory beside it.

### What makes the installs run

The table under [Admitted use](#admitted-use) describes installs that happen only if the job and its install steps run. The contracts hold three conditions for that:

- **Triggers.** The `documentation` job's contract, which reads the same workflow, requires the triggers to be exactly a push to `main` and every pull request.
- **Only reviewed job-level keys.** No covered job may carry a job-level `if`, whatever its value: the contract does not evaluate expressions, so `if: true` is refused as `if: false` is. The allowlist also refuses the other job-level keys that can skip, hold, cancel or multiply a job. A `needs` matters most among them: GitHub skips a job whose dependency was skipped, and a skipped job reports no failure.
- **No condition on a reviewed install step.** The install-action step admits only `name`, `uses` and `with`, and the reviewed `strace`, `b3sum` and `btrfs-progs` steps only `name` and `run`, so an `if` on either is refused.

These conditions do not make the jobs' checks run. [Limits](#limits) names gaps I know of; treat it as a list of examples, not as complete.

### Limits

- The contract reads the workflow text. It cannot see what the `dependency-policy` action downloads at run time. The `b3sum` bytes are checked at run time by the digest in the step, not by the contract.
- The `install` rule is a word match on each `run` body. Every other `run` step of these five jobs is unreviewed by this contract, unlike the `documentation` job's. Such a step can fetch an executable without the word `install`, for example with `curl`; replace an installed tool, for example by writing over `~/.cargo/bin/b3sum`; or write to `$GITHUB_ENV` or `$GITHUB_PATH` and so change what later steps run. The contract detects none of these.
- Only a step that the `install` rule matches has its fields restricted. An unreviewed `run` step may set `shell`, `env`, `if` or `continue-on-error`.
- The checkout step's inputs and other fields in these jobs are not checked, only its pin. A checkout step may carry an `if`.
- The contract requires the install action exactly once and nothing else to be present. A workflow that deletes the `strace` step, or the check steps that follow the install, is admitted by this contract. The test-command inventory refuses a workflow that drops a reviewed check command; it does not read the `strace` step.
- The workflow-level `concurrency` group is not read. It cancels a run in progress when a newer one starts on the same ref.
- The value of a job's `name` is not checked.
- `strace` has no version pin. The observed run found 6.19 already present in the runner image.
- `btrfs-progs` has no version pin. It formats a disposable image as the ordinary runner user and enters no Keep code. The `mkfs` programs for ext2, ext3 and ext4, and `mount`, `umount` and `sudo`, come with the runner image and are not installed by the job. A missing one fails the job, because its campaigns pass `--required`.
- The macOS jobs install no tool. The `fuzz-smoke` job is excluded: its `cargo-fuzz` and nightly toolchain versions come from `fuzz/campaign.env`, and this contract does not read that job. That job builds `cargo-fuzz` from source with its published lockfile; [the `cargo-fuzz` Rustix advisory finding](cargo-fuzz-rustix-xattr-advisory.md) records what that lockfile resolves.

## Alternatives considered

- **Install `b3sum` through `taiki-e/install-action` and `cargo-binstall`,** the previous install. It trusted a QuickInstall signature whose key was unreviewed and held no digest here. Replaced by the pinned release download under issue #241.
- **Build `b3sum` with `cargo install --locked`.** This trusts crates.io sources instead of a prebuilt binary, at the cost of compiling on every run and of a second lock graph that `cargo audit` does not cover.
- **Set `fallback: none`.** The install would fail, because the pinned action has no `b3sum` manifest.
- **Pin every `run` step of all five jobs,** as the `documentation` job does. Each CI edit would then need a matching contract edit, for steps that install nothing.

## Failure and recovery

A refused workflow fails the `documentation` job before any tool output is admitted. A failed install fails its own job. If the upstream asset is renamed or removed, or its bytes change, the `b3sum` step fails closed on the download or the digest check; recover by choosing a release and updating the digest as described above. Neither leaves state behind; the next run starts on a fresh runner.

An automated update of `taiki-e/install-action` now fails the contract until the pin in `tool_install.rs` and this record are updated together. That is the intended review point.

## Review triggers

Repeat this review when any of these changes:

- the `taiki-e/install-action` commit, which can change the manifests behind the `dependency-policy` installs;
- a tool, a tool version, or an install-action input;
- the version, URL or digest of the `b3sum` binary, or a release asset that is renamed or removed (the step then fails closed: pick a new release and follow the update procedure above);
- a tool-install job changes its runner, or needs a job-level key other than `name`, `runs-on` and `steps`: the contract refuses the key until the allowlist in `tool_install.rs` and this record change together, so decide then what the key does to whether the installs and checks run;
- a tool-install job gains a new action;
- the workflow's `concurrency` setting changes, or a step is removed from any covered job, because this contract reads neither; [the test-command inventory](../../xtask/src/documentation_integrity/workflow_contract/test_command_inventory.rs) now refuses the removal of a reviewed `cargo` command;
- a `run` step is added to or changed in any covered job, because the contract reviews only bodies containing `install`: check by hand that it fetches or replaces no executable and writes neither `$GITHUB_ENV` nor `$GITHUB_PATH`;
- a CI-installed tool crosses into production code, a public API, or a durable format.

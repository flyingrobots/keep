# Reader-visible state after process death

Change kind: test-oracle repair. Owner: `@flyingrobots`. Subject: retention generation and selected-root bytes observed after a real publication child is killed (#99).

At parent `276f0e7`, the retention crash runner checked the recovery receipt and forward retry, without independently reading the recovered snapshot.

The restart verifier now loads `FilesystemRetentionSnapshot` after recovery and before retry, with a bounded catalog read policy.

The crash coordinate determines the expected state: before a complete head-stage write, no retention head or selected root may be visible; from completion of that write onward, recovery must expose generation one and exactly the golden publication input's root bytes.

The expected state does not come from the recovery receipt; the root decoder supplies only the golden input's namespace for the public read.

The reader snapshot is dropped before forward retry, so the new verification does not retain its fence across publication.

Calibration substitutes `wrong` for the public reader's verified returned root bytes and runs `cargo xtask durability-crash-matrix --case KEEP-CRASH-046 after` in a disposable copied Docker tree.

With that same production mutation, the parent verifier passes and the revised verifier fails at `verify recovered selected root bytes`, reporting expected and observed payloads.

A separate production mutation makes `retention_head()` return `None`; the revised verifier fails at `verify recovered retention generation`, reporting `expected Some(1), observed None` at the same crash coordinate.

Each calibration uses a fresh build target, and neither mutation enters the committed product code.

The complete retention process-death sequence passes in copied Docker with `cargo xtask durability-crash-matrix --sequence retention` and `cargo run --quiet --locked --release --package xtask -- durability-crash-matrix --sequence retention`.

Both workspace Clippy configurations with `-D warnings`, formatting, and the source-structure check pass.

This is product runtime evidence delivered by repository tooling: the assertions read Keep's public outputs after killing and reaping a real child, rather than asserting harness case counts or implementation structure.

The crash coordinate is the deterministic replay artifact; the sequence covers the runner's declared before/during/after positions for initial retention publication, not arbitrary schedules, successor publication, stacked faults, or power-loss behavior.

## Export retention observations

The opt-in export covers the retention sequence on provisioned ext4. The
[filesystem conformance RFC](../rfcs/filesystem-conformance.md) defines the
review question. A run with no export option keeps the existing behavior.

The following Linux example is illustrative. Use a guarded campaign runner
with loop devices and the mount permissions required by `filesystem-campaign`.
Build the candidate from a clean checkout first. Supply its full lowercase
commit name. Freeze the plan outside the checkout. Have the reviewer check
its inventory and retain its BLAKE3 digest independently before the run.

```sh
export KEEP_EVIDENCE_REVISION="$(git rev-parse HEAD)"
export KEEP_EVIDENCE_PLAN="$HOME/retention-plan.json"
cargo xtask durability-crash-matrix --sequence retention --freeze-plan "$KEEP_EVIDENCE_PLAN"
b3sum "$KEEP_EVIDENCE_PLAN"
```

Set `KEEP_EVIDENCE_RUNNER` and `KEEP_EVIDENCE_MKFS` to the runner label and
the installed mkfs.ext4 version. Use 1 to 96 ASCII letters, digits, periods,
hyphens or underscores. These labels and the source revision are operator
claims. Keep measures the binary and observes the kernel and scratch mount.
The mount driver alone cannot distinguish ext2 from ext4. Retain the outer
campaign provisioning report with the attempt.

```sh
cargo xtask filesystem-campaign ext4 --required --uses TMPDIR -- cargo xtask durability-crash-matrix --sequence retention --export "$HOME/attempt-001"
```

Use a fresh child of the same output directory for every attempt. Its name
accepts the label alphabet except periods. Each attempt receives a fresh random 256-bit identifier. Existing
directories are refused. After any error retain the partial attempt and
start a new one. Never combine cases across attempts.

## Require an independent launcher record

The exporter seals `index.json` before the outer launcher rechecks placement,
checks scratch use and releases the filesystem. A complete index alone
cannot qualify an attempt. The trusted runner must retain the following
record separately from the candidate bundle after the outer command ends.

- Bind the exact command, runner identity, candidate commit and independently
  approved plan digest to the run ID from `index.json` and the BLAKE3 digest
  of the exact `index.json` bytes.
- Record the outer process exit status or signal and the digest of its
  complete provisioning report. Keep the original report in trusted
  storage. It can contain local paths.
- Require an actual ext4 provisioning event, initial placement for both
  scratch roots, both post-run directory identities on their admitted
  mounts, `TMPDIR was used`, successful cleanup and outer exit zero.
  Reject skipped campaigns. The [campaign checks](../testing/enforcement.md#provisioned-filesystem-campaigns)
  describe those observations.

The reviewer must obtain the record from the trusted runner independently,
recompute the index and report digests, match the run ID and check each
observation. Refuse acceptance if the record is missing, belongs to another
attempt, differs from the bundle or shows any failure. For example, if
the child completed all 51 cases but the launcher then refused a moved
scratch directory, preserve the attempt and reject it. Neither the exporter
nor this review procedure assigns a producer verdict to a case.

## Collect a hosted run

A same-repository pull request branch ending in `-retention-evidence`
opts into an extra step in **Provisioned filesystem campaigns**. Review
the workflow, collector and planned laws at the tested revision before
trusting the record. The hosted checkout can be a test merge. Match both
the pull request head and the tested revision. A plan hash printed before
execution binds that input, but does not independently approve its laws.

The step measures free space, build caches, campaign data and launcher
output. It requires 51 GiB free, including 1 GiB of headroom above the
50 GiB floor. A transient service runs as the runner account, with a
1.5 GiB private temporary filesystem, a 1 GiB ext4 image, two CPUs,
4 GiB of memory, 128 tasks and a 420 second deadline. The exporter
limits indexed output to 2,048 files of at most 65,536 bytes each.
The launcher log must fit below 1 MiB. A failed guard or absent receipt
leaves the campaign unverified.

Obtain the job log directly from the trusted workflow run. Retain
`KEEP_RETENTION_PLAN`, the launcher record and `KEEP_RETENTION_OUTER`
separately. For the same step, concatenate only the base64 payloads
following `KEEP_RETENTION_V1` in order. Require `KEEP_RETENTION_END`.
Decode, check the archive SHA-256 and the 2 MiB compressed limit, then
decompress gzip. In `keep.campaign/1`, encode the `index` object and
each JSON member of `files` with the canonical encoding below. Decode
each binary and marker string from hexadecimal. Validate every indexed
length and digest before using these bytes.

The collector only transports public fixture bytes, their allowed write
prefixes and exact boundary markers. The launcher report uses two
substitutions for the fixed temporary directory and loop device prefixes.
To recompute its original digest, replace `@scratch-` with
`/tmp/keep-fs-` and `@loop-` with `/dev/loop` in `launcher.report`.
Preserve its final newline. Check the report, index and plan against
the runner hashes and review the outer observations as above. The
packet cannot establish its own authenticity.

Before launch the workflow pins the reviewed 51-coordinate inventory
by SHA-256 after removing only `candidate_commit` and `candidate_binary`
with `jq -cSj`. It also checks the tested revision and records the full
plan hash. A changed inventory requires a fresh independent review
before updating the pin.

A failed launcher or later collection error keeps the step failed.
Read `KEEP_RETENTION_STATUS` for the launcher and capture exit codes.
A separate `KEEP_RETENTION_DIAGNOSTIC_V1` stream carries
`keep.campaign-diagnostic/1`. It can include incomplete attempts without
an index. The diagnostic preserves available public records, hashes the
retained log and substitutes a length and digest for rejected file bytes.
Unsafe names, links, oversized files and inaccessible entries can be
omitted. Never merge this stream into a complete run or accept it as one.

## Inspect the bundle offline

The [version 1 profile](retention-export/rationale.md) uses compact UTF-8 JSON with ASCII field names in ascending byte
order, shortest decimal integers and no trailing newline. Each document
names its schema. References give a relative path, byte length and lowercase
BLAKE3 digest of the exact file. Check the following before using the data.

1. Compare `plan.json` with the independently reviewed digest. The exporter
   also requires exact equality with the supplied file before the first case.
2. Compare `index.json` against every file except the index itself. Require
   the full planned case set and matching run and plan identifiers. Missing
   files, an interrupted case or a missing index leave an incomplete run.
3. Check `environment.json` and the outer placement report. This harness uses
   a repository-only writer reopen. The observations provide no production
   admission evidence.
4. For each case, follow the boundary marker and supervisor event. Check the
   point, position, occurrence, readiness byte and actual termination signal.
   Match the prepared coordinate with the frame emitted at the reached storage
   hook. The parent checks the frame before terminating the blocked child.
   The diagnostic summary retains the byte count and digest of the bounded
   stderr tail to avoid publishing raw diagnostic paths.
5. Read the `first` and `recovered` observations under `artifacts/`. Compare
   generation, raw head digest and selected root digest together with the
   corresponding plan tuple. Check artifact bytes independently. At
   `KEEP-CRASH-046-after-0` the first reader sees no head or root. Recovery
   exposes generation one with the frozen root. Substituting a valid
   generation-two root breaks that pair. A later retry cannot supply either
   missing observation.
6. Compare the ordered recovery steps, retry observation and final tuple
   with the plan. For a truncated stage, check the refusal name, stage,
   minimum and observed lengths twice. Compare the stored relative names
   and byte digests before recovery, after recovery and after retry.
7. Compare the outer provisioning report with the placement record and the
   opened store, retention directory, bundle segment, catalog and head in
   each case. The launcher passes the formatted kind, formatter, mount ID and
   image size to its child. This binds observations within the campaign.
   The environment alone cannot authenticate a launcher to an outside
   reviewer.

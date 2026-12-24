# RFC: Filesystem conformance in Keep

- Status: Draft for review
- Date: 2026-12-23
- Applies to: Keep and [Axio](https://github.com/flyingrobots/axio)
- First candidate: Linux Btrfs, one writable subvolume
- Decision requested: Approve a reusable suite and an offline Axio pilot. Keep production admission unchanged.

This is a proposal. Nothing in it describes behavior that exists on `main` unless it says so. What Keep admits today is in [filesystem platforms](../architecture/filesystem-platforms.md).

## 1. The experiment that decides whether this works

Run Keep's retention publication test on a real Btrfs volume. Kill the writer after it reaches a named publication boundary. Before retrying, open the store in a fresh process and record which retention head and root the reader actually sees. Can an independent reviewer determine, offline, whether those exact bytes were legal at that boundary?

Now remove the reader observation from the evidence bundle. Leave the green test summary intact. Axio must withhold eligibility and name the missing observation. If it still passes, we have built a second test reporter.

Repeat on ext4 with the same logical fixture. Expected content and recovery rules travel across filesystems. Device numbers, inode numbers and scheduling do not have to match.

## 2. Scope of a verdict

The unit of qualification is a Keep revision and build, filesystem profile, observed environment, law set and failure model. A successful campaign supports only that tuple. It says nothing about arbitrary Btrfs deployments, OverlayFS above Btrfs, or the lifetime of a container volume.

| Actor | Responsibility |
| --- | --- |
| Keep maintainers | Specify legal outcomes, profile predicates, fixture bytes and required cases in reviewed, versioned inputs. |
| Test supervisor | Provision disposable storage, establish actual placement, observe child processes and preserve raw artifacts outside the tested volume. |
| Keep under test | Execute production storage operations and expose existing named crash boundaries. |
| Axio | Evaluate the frozen requirements against supplied evidence offline and issue a replayable decision. |
| Owner | Decide whether to ship the exact supported profile after reviewing evidence and limitations. |
| Keep at runtime | Check the actual opened store against the supported profile on each admission route. Refuse missing observations. |

Axio stays out of Keep's runtime dependency graph. A receipt grants no mount permission. No disk format, content ID, catalog codec or recovery state machine changes are proposed.

## 3. Reuse the existing machinery

Keep's platform design already separates shared protocol adapters from native observations. Extend the Linux adapter through a profile predicate. Keep the common laws above it. Preserve typed refusals and the existing ext4 checks.

Start with the existing commands on an admitted scratch volume. The tests take their scratch root from `KEEP_TEST_SCRATCH_ROOT`, and the crash matrix takes it from `TMPDIR`. Set both to a directory on that volume.

```sh
cargo test --all-features
cargo xtask durability-crash-matrix --sequence retention
cargo xtask durability-crash-matrix
```

Extend the existing `xtask` harness to export observations. An independently reviewed inventory must enumerate the exact case keys before execution. Include all seven current campaigns: segment, catalog, head, recovery-discard, retention, retained-catalog and initialization. The current 194 coordinates across 62 boundaries are a reconciliation baseline. Equal counts can conceal missing cases. Compare sets, including per-directory variants, and require review of additions and removals.

Use the existing retention reader oracle as the first source of expectations. Freeze legal combinations per coordinate. Allowing any old or new head independently of its root would accept impossible states.

## 4. Reusable law inventory

Each law declares a stable ID, fixture, required capabilities, stimulus, observable fields, legal relations, failure model and a negative control. The policy resolves applicability before execution. A runner cannot waive a law by claiming its environment lacks a capability.

| Law | Required observation | Control that must fail qualification |
| --- | --- | --- |
| PLACE | Opened root and every fixture reside on the selected profile. Capture live coordinates for root and protocol children. | Point scratch at ext4 while requesting Btrfs. |
| NAME | Exact protocol names, kinds and descriptor-relative traversal survive reopen. | Substitute a symlink or foreign mount and accept it. |
| AUTH | A competing writer is excluded. Reader fences survive contention and release on process death as specified. | Report simultaneous successful exclusive acquisitions. |
| OBJECT | An operation retains the required object identity through verification and publication. | Accept a byte-identical replacement where the protocol requires refusal. |
| PUBLISH | Link, rename, file sync and directory sync occur in the required order. Failures retain phase and effect information. | Remove a required sync observation while retaining a success receipt. |
| RECOVER | The actual kill coordinate, first reopen, recovery actions, retry and final verified bytes match one legal transition. | Supply a valid head paired with the wrong root. |
| SPACE | Data or metadata exhaustion preserves prior retained data and produces the documented error or uncertain effect. | Claim durable success after failed synchronization. |
| FORMAT | Shared fixtures reconstruct identical logical content and canonical bytes wherever the format requires equality. | Change one expected fixture byte. |

A test of a refusal passes only when the correct operation refuses for the expected reason and preserves the required state. An unavailable runner, timeout or harness crash cannot satisfy a refusal law.

## 5. First candidate: `linux-btrfs-v1`

Begin with a disposable local, single-device Btrfs filesystem, ordinary defaults recorded in the run manifest, one writable subvolume, and every Keep protocol directory inside it. Use a Linux VM or isolated runner. Provisioning privileges belong to a trusted setup step. Run the candidate with ordinary store-owner privileges.

**First engineering question.** Can the production adapter observe every condition that safety depends on? Separate lab configuration from admission requirements. A condition known only to the provisioning script cannot silently become a runtime guarantee. If a required predicate cannot be observed reliably, narrow or defer admission.

1. Observe filesystem type, mount and device coordinates, writability, exact-name behavior and subvolume identity through opened descriptors. Investigate Linux `statx` subvolume reporting, returned field masks and availability in the pinned Rust dependencies. Refuse missing required fields. Never infer a subvolume solely from inode 256.
2. Compare the root and protocol children before mutation and at existing authority revalidation points. Exercise initialization, reader and writer reopen, retention and recovery. Audit all paths that bypass profile checks in test builds. A bypass run cannot qualify production admission.
3. Build a writable snapshot with repeated inode numbers. Require independent roots to remain isolated. A read-only snapshot must refuse writable admission. A nested subvolume or foreign bind mount at a protocol child must refuse before mutation, even when the names and bytes look correct.
4. Verify hard-link publication and rename within the permitted domain. Record a cross-subvolume negative fixture. A late syscall error alone cannot prove preflight rejection.
5. Exercise real space pressure and injected phase failures separately. Record allocation setup and observed errors. A simulated metadata error cannot stand in for a real metadata exhaustion run.
6. Close all handles, cleanly unmount, remount and reconstruct retained bytes. Compare logical identities across reopen. Never persist live device coordinates as content identity.

The Btrfs subvolume model motivates these cases. Snapshots can preserve inode numbers and skip nested contents. Cross-snapshot lock coordination and rollback detection are outside this claim.

**Isolation during development.** Use an unshipped candidate revision with the proposed real admission path. Qualify that exact build. Keep released builds unchanged pending approval. Any change to the candidate before release requires fresh evidence for the resulting build.

## 6. Evidence contract

Freeze a trusted plan outside the candidate checkout. Bind it to the candidate commit and binary digest, dependency lock, harness and oracle revisions, profile, policy, expected case keys, fixture digests, allowed outcomes, required environment cells and repetition count. The evaluator obtains the expected plan digest independently of the submitted bundle.

| Artifact | Minimum contents |
| --- | --- |
| `plan.json` | Versioned requirements and full expected inventory, including negative controls. |
| `environment.json` | Runner identity, architecture, kernel, filesystem tools, mount observations, subvolume, build flags and placement checks. |
| `cases/*.json` | Plan and run IDs, case key, fixture, observed boundary, child termination, first reader result, effects, recovery and retry observations. |
| `artifacts/` | Raw supervisor events, relevant stored bytes, reader output, error observations and logs referenced by digest and length. |
| `index.json` | Exact input inventory with relative paths, sizes and digests. Exclude the resulting decision to avoid circularity. |
| `decision.json` | Separate canonical receipt binding evaluator, policy, subject, input index, per-law findings and aggregate result. |

Example of a proposed observation fragment for a synthetic fixture. The complete case would also reference the raw head and root bytes and supervisor record.

```json
{
  "law": "RECOVER",
  "sequence": "retention",
  "fixture": "initial-publication-01",
  "phase": "first-reopen",
  "observed": {
    "headGeneration": "1",
    "rootArtifact": "artifacts/root-01.bin",
    "retryStarted": false
  }
}
```

No producer-supplied pass flag carries authority. The trusted oracle maps observed bytes to the allowed tuples for the exact coordinate. For an observed generation 1, substituting generation 0's root must fail even if both files are individually valid. A later successful retry cannot repair missing first-reopen evidence.

Record a supervisor-confirmed boundary handshake and actual child termination. Kill only after confirming the intended coordinate. Preserve all attempts. A failed case followed by a passing retry stays visible. Restarting a campaign produces a new run ID. Never splice partial runs into a passing one.

## 7. Axio evaluation

Axio currently evaluates merge and release evidence. This RFC proposes a new offline filesystem profile and verifier. Existing release artifact checks can inform the implementation. A GitHub check conclusion alone cannot represent these laws.

Keep owns a small, versioned vocabulary of predicates such as equality, exact set coverage, ordered events and membership in a reviewed table of legal tuples. Axio evaluates these independently using a pinned decoder or independently checked fixture bytes. Never execute code supplied in a bundle. A predicate the evaluator cannot interpret blocks eligibility.

1. Validate schema versions, bounded sizes, unambiguous keys, paths and artifact digests. Reject missing, duplicate, escaping or symlinked inputs.
2. Verify the expected subject, trusted plan, runner provenance, profile observations and run bindings. A matching digest establishes byte identity. Trust in the supervisor remains an explicit assumption.
3. Compare required and observed case sets exactly. Resolve each predicate from raw evidence. Keep all reasons in stable case-key order.
4. Emit a proposed domain result of `ELIGIBLE` only for complete passing evidence. `VIOLATED` means a demonstrated contradiction. `INCOMPLETE` means missing or unusable evidence. Preserve both classes of findings when they coexist, with violations taking precedence. Malformed inputs that prevent a receipt are evaluation errors and never eligible.
5. Serialize using Axio's RFC 8785 convention. Use decimal strings for wide counters. Exclude evaluation wall time, absolute paths and random ordering from deterministic decisions. Re-evaluate identical inputs offline and require byte-identical receipts.

Two executions can produce different raw evidence and receipt digests while satisfying the same laws. Byte replay applies to evaluation of a fixed bundle. Cross-filesystem equivalence applies to the declared semantic projections.

**Exam for the evaluator.** Start from a known-good ext4 bundle. Independently remove a coordinate, duplicate another to preserve the total, change the policy, swap a binary, substitute the wrong scratch volume, omit a sync, forge a success summary, mix two runs and alter a root while updating the untrusted index. Every mutation must withhold eligibility for the intended reason. Reordering an unordered listing must preserve the verdict. Test both stale digests and internally consistent but illegal observations.

## 8. Evidence limits and rollout

| Campaign | Claim it can support |
| --- | --- |
| Process death | Recovery after a writer dies while the kernel and cache survive. |
| Clean remount | Persistence across orderly teardown and reopen. |
| Injected I/O failure | Behavior on the named error paths actually exercised. |
| Abrupt VM reset | Separate future campaign under an explicit virtual disk and cache model. |
| Physical power loss | Outside v1. No prior row establishes this claim. |

Run ext4 as the Linux reference. Retain native default and case-sensitive APFS coverage with their own observations and applicability rules. Keep's [prior APFS evidence](../testing-evidence/filesystem-platform-adapters.md#native-execution) documents a run that used the wrong scratch volume. This is why PLACE runs before every campaign and checks actual fixture placement.

A developer may skip unavailable environments with a visible reason. Required qualification cells remain incomplete. Preserve the plan, raw inputs and decision with the reviewed candidate so another maintainer can replay the decision without mounting Btrfs. Requalify changes to the tested binary, platform adapter, laws, oracle, policy or claimed environment. Expanding the kernel or mount matrix requires new cells.

## 9. Delivery order and exit criteria

| Step | Owner | Evidence required to finish |
| --- | --- | --- |
| 1. Retention slice | Keep | Export one ext4 campaign with actual placement and first-reader evidence. Show the missing-observation control fails. |
| 2. Offline evaluator | Axio | Replay the slice byte-for-byte and reject the mutation corpus with stable reasons. |
| 3. Shared inventory | Keep | Reconcile all existing crash coordinates, add common laws and reproduce reference outcomes. Keep APFS regression coverage green. |
| 4. Btrfs probe | Keep, parallel with 1–3 | Reproduce native placement, identify observable predicates and document any unresolved admission obstacle. |
| 5. Candidate qualification | Keep and Axio | Run the complete plan on the candidate, including Btrfs-specific failures, then independently verify the archived receipt. |
| 6. Owner review | Maintainer | Review supported scope and residual risk. Record a separate enable, narrow or defer decision. |

Production enforcement in Axio requires separate authorization. WARP DRIVE can continue using existing supported state directories throughout. Even a successful Btrfs campaign leaves OverlayFS excluded. A container must expose the qualified filesystem directly at the actual state directory.

**First review question.** Can a reviewer distinguish a legal interrupted retention publication from a corrupt one using only the plan and artifacts, with the candidate binary unavailable? If the answer is no, improve the evidence before adding another filesystem.

## Amendments of 2026-12-23

The owner added these when the RFC was accepted as the direction for Btrfs. They extend the sections they name.

**A historical defect is the first negative control (sections 4 and 7).** At `a783487f`, Keep admits ext2 although its platform contract promises to refuse it, and all 12 `catalog_writer` tests pass there. A candidate that passes every functional test on ext2 is not eligible, and the evaluator must be able to say why when every test result is green. This case stays in the suite after the defect is fixed. Successful execution and correct admission are independent properties.

**Profile rules must rest on what the profile needs (sections 4 and 5).** The type in `/proc/self/mountinfo` names the driver a filesystem was mounted with. ext2 and ext3 mounted with `-t ext4` report `ext4` there, so the type alone does not establish the features of the format.

**The first Btrfs profile covers default settings only (section 5).** Copy-on-write can also be turned off for one file, and a new file inherits that from its directory. Mount options therefore do not establish how each file behaves, and the audit has to cover the inode attribute. `linux-btrfs-nodatacow-v1` is a possible later profile, with its own qualification against the same laws.

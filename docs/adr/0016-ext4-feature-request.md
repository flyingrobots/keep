# ADR-0016: Reading the ext4 Features Through the Open Directory

- Status: Proposed (accepted on merge)
- Date: 2026-12-24
- Owners: Keep Linux platform admission
- Related issue: [#478](https://github.com/flyingrobots/keep/issues/478)
- Depends on: ADR-0004, and the unsafe admission rules in [the Rust standard](../Rust%20Standards.md)

This record admits a third crate with unsafe code. It is the first one that Keep itself, and not only its repository tools, depends on.

## Context

ext2, ext3 and ext4 share one superblock magic. Admission has to tell them apart, and it has to know that a journal is in use. The owner's rule in #478 is to prefer an observation bound to the open descriptor, and to use another way only when the kernel does not know that observation.

Linux 6.18 added `EXT4_IOC_GET_TUNE_SB_PARAM`. It returns the feature words of the mounted superblock for an open file or directory, and it needs no capability. `has_journal` with `recover` on a writable mount shows a journal in use, and `extents` leaves out ext3. An ioctl is an unsafe call in Rust, because the kernel writes through a pointer whose type the compiler cannot check.

## Decision

The crate `ext4-feature-request` contains that one request and nothing else. Its public surface is one safe function, `read_features`, and the three words it returns. The unsafe code is one expression.

Admission asks this request first. It uses the safe observations of `src/adapters/linux_ext4_format/linux_ext4_journal.rs` only when the answer is `ENOTTY`, the kernel's word for a request it does not know. Any other failure is a refusal that carries the error code.

## The invariant

The kernel must write no more than the size of the Rust type that receives the answer. The request number encodes that size, and ext4 compares the whole number, so a kernel with another structure size answers `ENOTTY` and writes nothing. Two tests pin the size, the offsets and the number.

If the number or the type were wrong, one of these would happen:

- The number names another request that writes more bytes. The kernel would overwrite Keep's stack. This is the memory-safety risk, and it needs an error in both the encoded size and the kernel's use of it.
- The type has the right size and wrong offsets. Memory stays safe, but Keep would read other fields as features. It could then admit an ext2 store or refuse an ext4 store.

## Safe alternatives examined

| Alternative | Why it does not give the same answer |
| --- | --- |
| A safe wrapper in a dependency | rustix 1.1.6 and its main branch on 2026-12-24 wrap inode flags, block sizes, `FICLONE` and the ext4 resize, not this request. No other of the 75 locked third-party packages has it: `linux-raw-sys` holds number constants of older ext4 requests only. |
| `fstatfs`, `fstatvfs` | One type number for the three formats. The rest is sizes, counts and the identifier (`ext4_statfs`, v6.18). |
| `statx` | ext4 reports per-inode attributes only: append, compressed, encrypted, immutable, nodump, verity (`ext4_getattr`, v6.18). |
| Inode flags, which rustix wraps | The extents flag speaks for one inode, and an ext2 can have it. Nothing in them shows a journal in use. |
| Trying an operation, such as `fallocate` | Shows extents at most, and changes the store before it is admitted. |
| `/proc/self/mountinfo` | Names the driver. An ext2 mounted as `ext4` reads `ext4`. |
| `/sys/fs/ext4/<device>/journal_task` | Safe, and shows a journal in use. It is found by device name and not through the descriptor. This is the fallback. |
| A safe wrapper contributed to rustix | Possible, and it would let this crate be deleted. It is not available today. |

## What was measured

The safe observations alone gave the required result on every filesystem that #478 lists: ext4, also with an external journal, admitted; ext2, ext2 with extents and ext3 refused. **Keep does not need this crate to refuse ext2 and ext3.** They refused two supported filesystems that this request admits:

| ext4 with a journal in use | Safe observations alone | With this request |
| --- | --- | --- |
| Made with `-O inline_data`: a small directory has no extents flag | refused | admitted |
| `/sys` covered by a tmpfs, as a container may hide it | refused | admitted |

A review on 2026-12-24 found two more differences, one in each direction:

| ext4 with a journal in use | Safe observations alone | With this request |
| --- | --- | --- |
| Upgraded from ext3 with `tune2fs`, a store in a directory from before: the directory has no extents flag | refused; a copy in a new directory is admitted | admitted: the filesystem has the three features. The feature words were read on such a filesystem; a store was not opened with this request |
| Frozen, for example by `fsfreeze` or while an LVM snapshot is taken | admitted | **refused**: freezing clears `recover`, so the journal seems not to be in use |

The last row is a fault of this decision and not of the crate. It has to be solved before this record can be accepted, for example by reading `journal_task` when `recover` is the only word that is missing. That was not tried.

The first three were admitted before #478, which only compared the magic. Each result is in the [evidence record](../testing-evidence/ext-filesystem-admission.md).

## Consequences

- On Linux 6.18 and later the answer comes from the open directory, without a name lookup.
- Two ways of observing have to be kept and tested. The second one runs only on older kernels.
- Every new consumer or request needs a new decision.
- Without this crate, admission stays as it was before this change: it always uses the safe observations. The refusals are complete, and the cases above that they refuse stay refused.
- When rustix has a safe wrapper for this request, this crate has to go.

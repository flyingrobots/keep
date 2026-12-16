# Pull request changelog sections: rationale

This record explains the decisions behind `cargo xtask changelog` (flyingrobots/keep#383). The module documentation in `xtask/src/changelog.rs` and its submodules states the grammar and the format; this page says why they are shaped that way.

## Problem

Every merge put every open pull request into a conflict on adjacent `[Unreleased]` entries in `CHANGELOG.md`, and each conflict resolution forced a full CI rerun. The entries had no reason to live in the same file until a release.

## Decisions

### The release alone writes `CHANGELOG.md`

Contributors describe a change in their pull request's `## Changelog` section. The `PR Changelog` check refuses a pull request that edits `CHANGELOG.md`, and `cargo xtask changelog release` builds a release section from the sections of the pull requests merged on a first-parent range. Two pull requests can no longer conflict over the changelog, because neither touches it.

### The section is optional and never fails the check

Outside contributors would not reliably fill in a required section, and a required check that strangers fail is friction with no payoff. A missing, empty or `none:` section adds no entry, which the release author can supply by hand. An unreadable section (a nested heading, an unclosed fence, an unterminated comment, entries after `none:`) also passes, with a warning, because a body parser must never block a merge. The release refuses an unreadable section by pull request number rather than guess what its author meant; fixing the description and rerunning the release recovers. Echo, whose grammar this ports, requires the section; Keep does not.

### A description edit runs only the lightweight check

The check reads the description, so it must run on `edited`. The Rust CI workflow must not: an edit changes no code, and rerunning the macOS jobs for a typo in a description spends the account's scarcest runners. The check therefore lives in its own workflow, and a workflow contract pins both workflows' triggers.

### Release inputs are committed

The release reads each description as it stands at release time. A description edited later would change what a re-run of the release prints, so `release --write` commits `docs/releases/VERSION.release-inputs` beside `CHANGELOG.md`. The record holds each pull request's number, merge commit, merge time and section text, so `cargo xtask changelog replay` renders the release section from it byte for byte without reading GitHub.

The record is a protocol, `keep.changelog.release-inputs/v1`, not serializer output. It is line-oriented text with the section text stored verbatim behind a byte length, so it needs no escaping and stays readable in review. The decoder admits only the canonical spelling: it refuses unknown or reordered fields, out-of-order or duplicate blocks, trailing bytes, and any record whose re-encoding differs from its bytes. Golden fixtures pin the encoding and the rendering.

Each block carries the SHA-256 of its section text, as the issue specifies, so a hand edit of a recorded section is refused rather than released. SHA-256 is computed in this repository (`section_digest.rs`, about sixty lines held to the FIPS 180-4 vectors) because it is an audit aid, not an identity primitive, and a new dependency would need its own admission for one checksum. BLAKE3 was rejected only because the issue names SHA-256, which `shasum -a 256` reproduces on any host.

### Ordering is a function of the inputs

Entries are ordered newest merge first, and the higher pull request number first between equal merge times. The order never depends on the order Git lists merges or `gh` answers, so the same inputs render the same bytes; a golden test renders every one of the 720 orders of its six recorded answers.

### Nothing generates an entry

An entry is the contributor's text, copied as written. The release adds only the `(#N)` reference and the indentation that keeps later paragraphs inside the first list item. No tool summarizes, rewrites or invents changelog text.

### The transition cutoff is a safety net

Pull requests created before `EDIT_CUTOFF` in `edit_check.rs` may keep the `CHANGELOG.md` edit they were opened with, so this change cannot strand them. They should still move their entry into their `## Changelog` section; the cutoff is not the migration plan.

## Alternatives rejected

- Keep editing `CHANGELOG.md` and merge with a union driver: union merges silently duplicate or interleave entries, and they do not stop CI reruns.
- One file per change under a fragments directory: it removes conflicts but still touches the tree for every change and adds a format contributors must learn; the pull request description already holds the text.
- Port Echo's Python script: `AGENTS.md` forbids Python, and the release needs typed refusals.
- Generate entries from commit messages or with a model: entries would no longer be the contributor's words, which the issue forbids.

## Failure modes and recovery

- A first-parent commit that names no pull request, such as a direct push, refuses the release by commit; the release author chooses a range or writes that entry by hand.
- `gh` naming a different merge commit than the first-parent line refuses the release.
- `release --write` computes everything first, creates the record (refusing to replace one), then rewrites `CHANGELOG.md`. A run that dies between the two leaves an uncommitted record and an unchanged changelog on the release branch; `git status` shows it, and deleting the record and rerunning recovers.

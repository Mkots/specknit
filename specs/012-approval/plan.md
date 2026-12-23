# Implementation Plan: Approval of specifications with Minisign

**Branch**: `012-approval` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

`specknit.toml` gets a table `approvals`. A new module finds the protected files, checks their signatures and holds the
policy against a trusted revision. `check` and `verify` include its report. `specknit approve` signs.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: `minisign` for signatures and secret keys, `rpassword` for the password (already a dependency
of `minisign`). Runs `git` for the trusted base

**Testing**: `cargo nextest run`. The tests sign with generated keys through the library, because the command needs a
terminal

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, single binary

**Scale/Scope**: one command, one option, one table of settings

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Documents are not changed, and signatures are not traced |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Links, unused patterns and leftover signatures are named |
| IV. The user's text is safe | Pass. Only `FILE.minisig` is written, and only on request |
| V. One binary, no scripts | Pass. No Minisign has to be installed |
| VI. Small and personal | Pass. Requested in issue 37. One signature, no storage, no owners in the report |

## Decisions

### One policy for all profiles

A weaker profile would be a way around the policy.

### The tip of the base, not the merge base

The policy comes from the tip, so an old starting point does not bring back an old policy. The merge bases only decide
whether the change itself touched the policy or deleted a file.

### A changed policy fails

If only the documents were checked, one change could switch the protection off with all signatures in place, and the
next one could change the documents. Projects that want to change the policy without overriding the check protect
`specknit.toml` as well.

### No legacy signatures

The signature of a hash and the legacy signature of a file differ only in an unsigned mark. Accepting both would allow
a file that consists of the hash of an approved one.

### One suffix for both algorithms

Minisign 2 creates SLH-DSA keys and stores their signatures as `.minisig2`. specknit accepts these keys, but keeps the
name `.minisig`, so that a document has one approval.

## Project Structure

### Source Code (repository root)

```text
src/approval/policy.rs    # keys, rules and patterns
src/approval/scan.rs      # the protected files in the working tree
src/approval/signature.rs # one signature: making and checking it
src/approval/sign.rs      # specknit approve
src/approval/report.rs    # the result and how it is shown
src/approval/mod.rs       # the check, and the comparison with a trusted base
src/git.rs                # files and contents of the trusted base
tests/approval.rs
```

**Structure Decision**: `check` and `verify` get the finished report and only add it to their own.

## Complexity Tracking

No violations.

# Implementation Plan: Results tied to the content that was tested

**Branch**: `039-fingerprint` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

A run records the commit and the files that differ from it, with their IDs in Git. `src/verify/freshness.rs` compares these IDs with
those of the files that are there now. The modification times stay for reports that have no fingerprint.

## Technical Context

**Language/Version**: Rust and TypeScript, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. Git makes the IDs

**Testing**: `cargo nextest run`, and Vitest for the reporters

**Target Platform**: macOS and Linux

**Constraints**: offline. The reporters do not need the `specknit` program

## Stack and decisions

- [ADR-0006](../../.specify/memory/adr/0006-tell-what-a-run-tested-with-git.md), proposed: a commit and the changes, and no
  digest of our own.

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags and the trace do not change |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. This closes one, and each fallback has a warning |
| IV. The user's text is safe | Pass. Only files in `.specknit/`, which Git ignores, are written and removed |
| V. One binary, no scripts | Pass. nextest starts a command of `specknit` |
| VI. Small and personal | Pass. Asked for in issue 98 |
| VII. Scope of responsibility | Pass. Runners stay responsible for compiling what is there |

## Decisions

### Each file, not one digest

One digest of the workspace cannot say which file differs, and a change of the README would make it useless. With IDs for each
file, a command compares exactly the files that it looks at, such as the inputs of one test, and names the one that differs.

### Who writes it

The reporters ask Git themselves. JUnit has no place for it, but nextest tells its setup scripts the ID of the run and writes the
same ID into the report. So `specknit fingerprint` is a setup script, and the ID joins its file with the report. Setup scripts are
still called experimental in nextest and have to be switched on.

### `commit` stays

A report with `commit` was already about a clean checkout, so reports of older reporters keep their value. The new field
`workingTree` appears only if there were changes, and never together with `commit`. That fits version 1 of the format.

### Current content is always read

`git status` trusts the times in its index. `git hash-object` reads each file, so the comparison uses that, once for each file and
command, in one process for all files that are known beforehand. It applies the filters of `.gitattributes`, so other line ends do
not count.

### Deleted files

The trace does not list what is gone. A deleted file counts if files of its kind are looked at, so a deleted image does not make
results outdated and a deleted module does.

### Another commit

Locally the content decides, so committing what was tested needs no new run. With required fingerprints another commit is an error,
as CI tests the commit that it judges.

### Cost

The benchmark of 0.3.0, 41 packages with 40 reports, median of 5 runs on the same computer. The reports of the second column have
fingerprints:

| `specknit gate` | Before | After |
|---|---|---|
| everything | 470 ms | 591 ms |
| `--base`, one package changed | 439 ms | 528 ms |
| `--base`, shared helper changed | 457 ms | 620 ms |

The first version took 1017 ms, because it asked Git once for each report. Hashing itself is not worth a crate of its own.

## Project Structure

```text
src/git.rs                              # the state of the working tree, IDs of files
src/runners/tested.rs                   # the fingerprint as it is written
src/verify/fingerprint.rs               # `specknit fingerprint`, and the present content
src/verify/freshness.rs                 # the comparison
packages/reporter-core/src/environment.ts
schemas/                                # `workingTree`
tests/fingerprint.rs
```

**Structure Decision**: one more module in `verify/`, because every command asks for the age of results there.

## Complexity Tracking

No violations.

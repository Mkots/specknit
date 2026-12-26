# Implementation Plan: Installation from npm

**Branch**: `018-npm` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The executables of the release archives go into npm packages, one for each platform. A launcher in the package `specknit`
starts the one that npm or pnpm chose. The release workflow builds, checks and publishes them.

## Technical Context

**Language/Version**: Node.js 18 or newer for the launcher, without dependencies. Bash and Node.js for the scripts

**Primary Dependencies**: npm Trusted Publishing, GitHub Actions

**Testing**: `cargo nextest run`, which needs Node.js and npm for `tests/npm.rs`, and the job `npm packages`

**Target Platform**: Linux x86-64 with glibc 2.34, macOS 11

**Project Type**: packaging of the command-line tool

**Constraints**: macOS runners only for a tag, or when a maintainer asks for them

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The executable is the same |
| II. Traced requirements | Pass. Four requirements have code and no test, each with the reason |
| III. No silent failures | Pass. A missing executable is explained and exits with `2` |
| IV. The user's text is safe | Pass. No document is written |
| V. One binary, no scripts | Pass. The launcher only starts the binary, and the archives work without Node.js |
| VI. Small and personal | Pass. Asked for in issue 15 |

## Decisions

### Generated manifests

All manifests are made from `Cargo.toml` and `npm/targets.mjs`, so their versions cannot differ.

### Platform packages in a personal scope

They are named `@mkots/specknit-linux-x64` and so on. An organization on npm for the scope `@specknit` would only be one more
thing to look after. Users install `specknit` and do not see these names.

### Linux is built in AlmaLinux 9

An executable that is linked on the Ubuntu 24.04 runner prints a warning of the loader on each start where glibc is older
than 2.39. The image has glibc 2.34, and gets updates until 2032.

### The static archives stay

They cover ARM64 and musl. Issue 15 asks for a glibc executable on npm, so that is a third archive.

### A registry for the smoke test

A small registry on the machine offers the packages before they are published. That shows which platform npm and pnpm
choose, which an installation from files does not.

### `npm publish`, not `npm stage publish`

A staged version waits for a person to approve it. The tag is that decision already.

### npm after GitHub

The launcher refers to the GitHub release for other platforms, so that is published first.

### Tests on macOS before a release, not in each pull request

Added for issue 171. The code has very few parts that depend on the system, and CI should not do more for a small change than it has to
(issue 90). A maintainer can start the same run by hand before the tag, so that a failure is not found only by the release.
One machine is enough, with Apple Silicon: the tests do not depend on the processor.

### Terminals in the tests without `script` and `setsid`

`script` has other options on macOS, and `setsid` does not exist there. `tests/common/terminal.rs` makes the terminal and the session with
rustix, which tempfile already brings along. Linux and macOS use the same code, so a run on Linux tests it for both.

## Project Structure

### Source Code (repository root)

```text
npm/launcher/               # the package specknit
npm/targets.mjs             # the platforms
npm/build.mjs               # archives to packages
npm/verify.mjs              # the check without running them
npm/smoke-test.mjs          # installation on Linux
npm/bootstrap.sh            # setup of npm, once
scripts/package-gnu.sh
.github/workflows/          # ci.yml, release.yml
tests/npm.rs
```

**Structure Decision**: apart from the crate, which does not know about npm.

## Complexity Tracking

No violations.

# Feature Specification: Installation from npm

**Feature Branch**: `018-npm`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Publish the Specknit CLI to npm for Linux and macOS" (issue 15)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Install with one command (Priority: P1)

A developer on Linux or macOS installs specknit with npm or pnpm, as they do with flashtrace, and uses it like any other
installation. They need no Rust.

**Why this priority**: Without it, macOS has no ready executable at all.

**Independent Test**: Install the package on Linux x86-64 with npm and with pnpm, and run `specknit --version` and
`specknit init`.

**Acceptance Scenarios**:

1. **Given** Linux x86-64 with glibc, **When** the developer runs `npm install -g specknit` or `pnpm add -g specknit`,
   **Then** only the executable for this platform is downloaded, and `specknit init` works.
2. **Given** a project with defects, **When** a script runs the installed `specknit trace`, **Then** it gets the exit code
   `1` and the same output as from the executable itself.
3. **Given** a platform without an executable, **When** the developer runs `specknit`, **Then** it names the supported
   platforms and exits with `2`.

---

### User Story 2 - Release for all platforms at once (Priority: P2)

The maintainer pushes a tag, and the same version appears on GitHub and on npm for every platform.

**Why this priority**: Publishing four packages by hand invites a release that is incomplete or mixed up.

**Independent Test**: Push the tag of a pre-release, and install it with the tag `next`.

**Acceptance Scenarios**:

1. **Given** a build that fails for one platform, **When** the release runs, **Then** nothing is published.
2. **Given** a release that stopped after some of the packages, **When** the job is repeated, **Then** it publishes the rest.
3. **Given** packages that do not need each other, **When** the release runs, **Then** it waits for npm as long as the slowest of
   them takes, not as long as all of them take together.

### Edge Cases

- Optional dependencies were left out of the installation.
- Linux with musl, or on ARM64.
- The executable is ended by a signal.
- The executable needs a newer system than the documentation says.
- npm has the version already, with other contents.
- A test passes on Linux and fails on macOS.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One package for all platforms

`req:npm/fr-001#1`

The package `specknit` MUST lead to the executable for Linux x86-64 with glibc, macOS Intel or macOS Apple Silicon. Each
platform has a package of its own that states the operating system, the processor and, for Linux, the C library. `specknit`
requires exactly its own version of them.

Needs: impl, test

#### FR-002: Installation without side effects

`req:npm/fr-002#1`

The packages MUST NOT have install scripts, and `specknit` MUST NOT download anything when it starts.

Needs: impl, test

#### FR-003: The same command

`req:npm/fr-003#1`

The installed command MUST pass on the arguments, the standard streams and the exit code of the executable unchanged. If a
signal ends the executable, the command MUST end so that its caller sees this.

Needs: impl, test, req:core/fr-027#*

#### FR-004: Unsupported platforms

`req:npm/fr-004#1`

Without a matching executable, the command MUST name the supported platforms and what to do, and exit with `2`.

Needs: impl, test, req:core/fr-027#*

#### FR-005: Checked executables

`req:npm/fr-005#1`

Before a release, each package MUST be checked without running it. A package MUST be refused if its executable is not the one
of the release archive, is for another platform, or needs a newer glibc or macOS than the documentation states.

Needs: impl, test

#### FR-006: Order of publication

`req:npm/fr-006#1`

Publishing MUST start only after all checks and builds have succeeded. `specknit` MUST be published only when npm offers all
packages for the platforms in the same version. A repeated run MUST skip what is already published, and fail if the contents
differ. Only a real release shows this, so there is no automated test.

Needs: impl

#### FR-007: No stored credentials

`req:npm/fr-007#1`

Publishing to npm MUST NOT need a stored token, and only the job that publishes to npm may have the permission. This is a
property of the workflow and has no automated test.

Needs: impl

#### FR-008: Pre-releases

`req:npm/fr-008#1`

A pre-release MUST NOT become the version that `npm install specknit` selects. Only a real release shows this, so there is
no automated test.

Needs: impl

#### FR-009: macOS only for releases

`req:npm/fr-009#2`

Machines with macOS MUST be used only for a tagged release, or if a maintainer asks for them when starting the release workflow by
hand. Such a run MUST check the code with Clippy and run the Rust tests on macOS, too, and nothing is published unless they pass. A test
that cannot run on macOS MUST be left out in the code, with the reason. This is a property of the workflow and has no automated test.

Needs: impl

#### FR-010: Publication at the same time

`req:npm/fr-010#1`

Packages that do not need each other MUST be published at the same time, and the wait until npm offers them MUST be shared. If one
of them fails, the others MUST still be published, and the job MUST fail and name the package. Only a real release shows this, so
there is no automated test.

Needs: impl

### Key Entities

- **Launcher**: the package `specknit`, which starts the executable.
- **Platform package**: a package with the executable for one platform.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- A pre-release can be installed on Linux and on both kinds of Mac.

### Outcomes Checked in CI

- npm and pnpm install the Linux package from a local registry, and download no other platform (job `npm packages`).

## Assumptions

- Windows is not supported.
- Linux on ARM64 and with musl keeps the static archives of the GitHub release.

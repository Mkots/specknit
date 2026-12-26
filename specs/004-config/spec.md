# Feature Specification: Project Configuration

**Feature Branch**: `004-config`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Add specknit.toml with local and CI profiles" (issue 17)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Stricter in CI than at home (Priority: P1)

A team wants lint warnings to be visible while a developer works, and to stop a change in CI. The policy is committed
with the project instead of being repeated in every workflow step.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Lint a project that has one warning with each of the two profiles.

**Acceptance Scenarios**:

1. **Given** a CI profile in which warnings fail, **When** a developer runs `specknit lint` on a project with a warning,
   **Then** the warning is shown and the exit code is `0`.
2. **Given** the same project, **When** anyone runs `specknit --profile ci lint`, **Then** the same warning is shown and
   the exit code is `1`.
3. **Given** a CI profile that enables reporting to GitHub Actions, **When** a step runs a command with that profile,
   **Then** the run page has its summary, and `--no-github-actions` turns that off for one command.

---

### User Story 2 - Trust the configuration (Priority: P2)

A developer wants to know which settings apply, and to be told about a mistake in the file instead of getting the
defaults.

**Why this priority**: A setting that is ignored without a word can turn a CI gate off.

**Independent Test**: Run `specknit check` with a valid file, and any command that uses settings with a broken one.

**Acceptance Scenarios**:

1. **Given** a configuration, **When** the developer runs `specknit check`, **Then** it shows the path of the file, the
   selected profile and the effective settings.
2. **Given** a misspelled key, **When** a command that uses settings runs, **Then** it exits with `2` and names the file,
   the line and the key.

### Edge Cases

- The file is missing, empty, not UTF-8 or a directory.
- A profile sets `false` where the shared configuration has `true`.
- The project was never set up with `specknit init`, and the command runs in a subdirectory.
- The configuration is broken, and the command was asked to publish its report.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One file for the project

`req:config/fr-001#1`

`lint`, `trace`, `verify` and `check` MUST read `specknit.toml` from the root of the project, also when they run in a
subdirectory. In a tree without `.specify/`, the nearest directory upwards that holds `specknit.toml` is the root.

Needs: impl, test

#### FR-002: Profiles

`req:config/fr-002#1`

The global option `--profile` MUST select the profile `local` or `ci`. Without it, the profile is `local`, in CI too.
Any other name is refused.

Needs: impl, test

#### FR-003: Order of precedence

`req:config/fr-003#1`

A setting MUST come from the first of these that has it: the options of the command, the selected profile, the shared
configuration, the built-in default. A value of `false` counts as set.

Needs: impl, test

#### FR-004: Lint threshold

`req:config/fr-004#1`

`lint.fail_on` MUST decide which findings make `specknit lint` fail: with `"error"`, the default, only errors, and with
`"warning"` warnings too. The verdict in every form of the report and the exit code agree, and the findings and their
severities stay the same.

Needs: impl, test

#### FR-005: Reporting to GitHub Actions

`req:config/fr-005#1`

`reports.github_actions.enabled` MUST have the same effect as `--github-actions` on `lint`, `trace` and `verify`. It is
`false` by default. `--no-github-actions` turns reporting off for one command.

Needs: impl, test

#### FR-006: Broken configuration

`req:config/fr-006#1`

If `specknit.toml` cannot be read, is not valid TOML, or has an unknown key or an invalid value, also in the profile that
is not selected, the commands that read it MUST exit with `2` and name the file, and the line and column if there is one.
Destinations that were requested by options record the error.

Needs: impl, test

#### FR-007: Effective settings

`req:config/fr-007#1`

`specknit check` MUST show the path of the configuration that was read, or that there is none, the selected profile and
the effective settings, as text and as JSON.

Needs: impl, test

#### FR-008: Kinds of files

`req:config/fr-008#1`

`impact.documentation`, `impact.runtime_inputs` and `impact.global_inputs` MUST each take a list of patterns for paths from the root of the
project, the same in both profiles. By default they are empty. A profile that sets them and an invalid pattern are refused.

Needs: impl, test

### Key Entities

- **Setting**: a named value that changes how a command behaves.
- **Profile**: settings for one situation, `local` or `ci`. What it leaves out comes from the shared configuration.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own CI uses the CI profile and still shows a summary for lint, trace and verify on the run page.

## Assumptions

- The path of an HTML report stays an option, so that several commands of one workflow can write separate files.
- Commands that use no settings accept `--profile` and do not read the file, so a mistake in it does not block them.
- `lint` has no option for the threshold. `--profile ci` reproduces the outcome of CI.

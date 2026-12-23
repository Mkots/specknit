# Feature Specification: Code Owners in Reports

**Feature Branch**: `005-codeowners`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Resolve CODEOWNERS in reports with GitHub and GitLab syntax" (issue 19)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know whom to contact (Priority: P1)

A reader of a report sees a finding in a part of the repository they do not know, and wants to know who owns it without
opening `CODEOWNERS` and working out which of its rules applies.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Enable the setting in a project with a `CODEOWNERS` file and a finding, and read each report.

**Acceptance Scenarios**:

1. **Given** a repository on GitHub, **When** a report has a finding in a file that several rules match, **Then** it
   shows the owners of the last of these rules.
2. **Given** a repository on GitLab with sections, **When** a file has owners in two sections, **Then** the report shows
   both, each with the name of its section.
3. **Given** a file that no rule matches, **When** it has a finding, **Then** the report shows no owners for it, and the
   exit code is what it always was.

---

### User Story 2 - One project, two platforms (Priority: P2)

A team develops on one platform and mirrors to the other. It selects the syntax with a profile instead of changing files.

**Why this priority**: Most repositories use one platform, and the first story serves them.

**Independent Test**: Run the same command with both profiles on a file whose owners differ between the platforms.

**Acceptance Scenarios**:

1. **Given** GitHub syntax in the shared settings and GitLab syntax in the CI profile, **When** the same command runs
   with each profile, **Then** each run uses the file and the rules of its platform.

---

### User Story 3 - Notice a broken file (Priority: P2)

A developer wants to hear that a rule is ignored, instead of wondering why an owner is missing.

**Why this priority**: Without it, a typo looks like a file without owners.

**Independent Test**: Break one line of `CODEOWNERS` and run a command.

**Acceptance Scenarios**:

1. **Given** a rule that cannot be parsed, **When** a command runs, **Then** it names the file, the line and the reason,
   and still shows the owners that the other rules give.

### Edge Cases

- The specknit project is a subdirectory of the repository.
- A GitHub rule has no owners, so that it takes a path out of an earlier rule.
- A GitLab section repeats an earlier name in another case, with other default owners.
- A GitLab exclusion is followed by a rule for the same file.
- The finding is about a directory, not a file.
- `CODEOWNERS` is a link that leads out of the repository.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Settings

`req:codeowners/fr-001#1`

Owners MUST be looked up only if `reports.codeowners.enabled` is `true`; the default is `false`.
`reports.codeowners.format` selects the syntax, `"github"` or `"gitlab"`, and has no default: enabling the lookup without
it is an error in the configuration. The optional `reports.codeowners.path` names the file, relative to the root of the
repository, and a path that leads out of it is an error too. Profiles override each setting on its own.

Needs: impl, test

#### FR-002: The file

`req:codeowners/fr-002#1`

Without a configured path, the first existing file MUST be used: for GitHub from `.github/CODEOWNERS`, `CODEOWNERS`,
`docs/CODEOWNERS`, and for GitLab from `CODEOWNERS`, `docs/CODEOWNERS`, `.gitlab/CODEOWNERS`. It is read from the working
tree, without a network connection.

Needs: impl, test

#### FR-003: Root of the repository

`req:codeowners/fr-003#1`

The file and all patterns MUST be resolved from the root of the repository, whatever directory the command runs in. The
root is the nearest directory with `.git` from the root of the project upwards, or the root of the project if there is
none.

Needs: impl, test

#### FR-004: GitHub rules

`req:codeowners/fr-004#1`

With the format `"github"`, the owners of a path MUST be those of the last rule that matches it, also if that rule has
none. Patterns follow the rules of gitignore without `!`, `[ ]` and an escaped `#` at the start, as GitHub documents.

Needs: impl, test

#### FR-005: GitLab rules

`req:codeowners/fr-005#1`

With the format `"gitlab"`, each section MUST be evaluated on its own, and its last matching rule gives the owners. A
rule without owners has the default owners of its section heading. Sections whose names differ only in case are one
section. A path that matches an exclusion has no owners in that section. Patterns match as GitLab documents.

Needs: impl, test

#### FR-006: Broken files

`req:codeowners/fr-006#1`

If the file is missing or cannot be read, or a line breaks the rules of the platform, the command MUST say so on the
error stream and in the reports that show owners, with the line if there is one. It continues with what the platform
would still use.

Needs: impl, test

#### FR-007: Owners in reports

`req:codeowners/fr-007#1`

The HTML reports of `lint`, `trace` and `verify`, and the JSON of `lint` and `verify`, MUST show the owners of each
finding with the names of GitLab sections, the path that was looked up, and the `CODEOWNERS` file and format in use. The
path is the file of a lint finding, the place of a defective item or a problem in the trace, and the source file of an
unverified test tag. For a finding about a feature directory it is the `spec.md` in it. A path without owners shows none.

Needs: impl, test

#### FR-008: Information only

`req:codeowners/fr-008#1`

Owners and problems with `CODEOWNERS` MUST NOT change an outcome, an exit code, the text output of any command, or what
`trace` prints as JSON. While the lookup is disabled, the reports are the same as without this feature.

Needs: impl, test

### Key Entities

- **Rule**: a pattern of `CODEOWNERS` and its owners.
- **Owner**: a user, team, group, role or email address, as it is written in the file.
- **Section**: a named group of GitLab rules that is evaluated on its own.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The HTML reports with owners are readable in a light and a dark browser theme.

## Assumptions

- specknit does not ask the platform whether an owner exists, may approve or belongs to a team.
- `verify` always knows the source file of a tag, so it never falls back to the owners of a requirement's spec.
- A profile that changes the format inherits a shared `path` like any other setting. Projects with two files set the path
  in each profile, or leave it out.
- The run summary of GitHub Actions stays short and shows no owners.
- Optional sections and numbers of approvals have a meaning for merge requests only. They are accepted and not shown.

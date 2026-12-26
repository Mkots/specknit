# Feature Specification: Core

**Feature Branch**: `001-core`

**Created**: 2026-12-22

**Status**: Implemented

**Input**: User description: "Spec-driven development from the command line, with every requirement traceable by an
unmodified flashtrace"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Trust the trace (Priority: P1)

A developer writes requirements in Markdown and wants to know at any moment which of them lack code or tests. A green
result must mean that nothing was overlooked, including entries that flashtrace skips without a word.

**Why this priority**: This is the reason specknit exists. It is useful for hand-written specs without anything else.

**Independent Test**: Run `specknit lint` and `specknit trace` on a hand-written spec, and compare with `flashtrace`.

**Acceptance Scenarios**:

1. **Given** a requirement without code, **When** the developer runs the trace, **Then** it names the missing code and
   test and exits with `1`, as `flashtrace` does.
2. **Given** a requirement whose ID has a typo, **When** the developer runs the lint, **Then** it names the file, the
   line and the reason, although `flashtrace` reports nothing.
3. **Given** a design item without needs that takes over a requirement, **When** the developer runs the lint, **Then**
   it reports the item, although the trace is clean.
4. **Given** two features of which one is complete, **When** the developer traces the complete one, **Then** the
   result is clean and the defects of the other are only counted.

---

### User Story 2 - Set up a project (Priority: P1)

A developer turns a repository into a specknit project with one command, and later updates it with the same command
without losing their own changes.

**Why this priority**: The rest of the workflow needs the templates and skills.

**Independent Test**: Run `specknit init` in an empty repository twice, edit a file in between, and run `specknit
check`.

**Acceptance Scenarios**:

1. **Given** an empty repository, **When** the developer runs `specknit init`, **Then** templates, constitution and
   skills exist, and `flashtrace` finds 0 items.
2. **Given** an edited template, **When** the developer runs `specknit init` again, **Then** the template is unchanged
   and named in the output.
3. **Given** a template was deleted, **When** the developer runs `specknit check`, **Then** it names the file and
   exits with `1`.

---

### User Story 3 - Take a feature from idea to tasks (Priority: P2)

A developer describes a feature in their own words, in English or Russian, and gets a spec, a plan and a task list
that
belong together. The tool always knows which feature is active and what comes next.

**Why this priority**: It removes the manual work of numbering, naming and copying templates, which could also be done
by hand.

**Independent Test**: Create a feature, set up its plan and tasks, and follow the reported next step.

**Acceptance Scenarios**:

1. **Given** a project with features 001 and 007, **When** the developer creates a feature, **Then** it gets number
   008, its own ID group and a spec, and becomes active.
2. **Given** a feature without a plan, **When** the developer sets up the tasks, **Then** the command refuses and
   names the step to run first.
3. **Given** a finished spec, **When** the developer asks for the status, **Then** the next step is the plan.

---

### User Story 4 - Let an agent do the work (Priority: P2)

A developer runs the workflow as skills in Claude Code. The skills call specknit and act on its output and exit codes.

**Why this priority**: This is the comfortable way to use the tool, and it builds on the other three stories.

**Independent Test**: Install the skills and go through all steps for a small feature.

**Acceptance Scenarios**:

1. **Given** a project after `specknit init`, **When** the developer opens Claude Code, **Then** there is a skill for
   each step of the workflow.
2. **Given** any command that a skill calls, **When** it runs with `--json`, **Then** its output can be parsed and its
   exit code tells findings from failures.

### Edge Cases

- A description that consists of an ID line must not add an item to the spec.
- A project without any feature is clean for `lint` and `trace`.
- `specknit trace` and `specknit lint` also work in a repository that `specknit init` never touched.
- Line endings that Git converted are not an edit.
- A project directory, such as `.claude/skills/`, is a link to another directory of the same project.
- A damaged list of installed files is reported, and `specknit init --force` repairs it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Same verdict as flashtrace

`req:core/fr-001#1`

`specknit trace` MUST print the same report and return the same exit code as the pinned version of `flashtrace` for
the same project, both as text and as JSON.

Needs: impl, test

#### FR-002: Whole project from any subdirectory

`req:core/fr-002#1`

`specknit trace` MUST analyze the whole project when it is run in one of its subdirectories.

Needs: impl, test

#### FR-003: View of one feature

`req:core/fr-003#1`

`specknit trace --feature` MUST limit the report and the exit code to one feature while the whole project is analyzed,
and MUST state how many defects lie outside the feature.

Needs: impl, test

#### FR-004: Broken IDs

`req:core/fr-004#1`

`specknit lint` MUST report, with file and line, every line that was meant to define an item but is not a valid
definition for flashtrace, and say why.

Needs: impl, test

#### FR-005: Broken keyword lines

`req:core/fr-005#1`

`specknit lint` MUST report a `Needs:`, `Covers:` or `Tags:` line that flashtrace ignores because of its indentation,
markup or spelling, or because it has no entries.

Needs: impl, test

#### FR-006: Broken forwardings

`req:core/fr-006#1`

`specknit lint` MUST report a line that was meant to forward a requirement but is ignored by flashtrace.

Needs: impl, test

#### FR-007: Requirements without an ID

`req:core/fr-007#1`

`specknit lint` MUST report a numbered requirement in a feature spec that is not followed by an ID of its own. For a
success criterion without an ID this is only a warning.

Needs: impl, test

#### FR-008: Items that need nothing

`req:core/fr-008#1`

`specknit lint` MUST report a requirement or design item in a feature directory that needs neither code nor a test,
because it would always count as satisfied.

Needs: impl, test

#### FR-009: Sample IDs

`req:core/fr-009#1`

`specknit lint` MUST report a valid ID in a code fence, an HTML comment, a template or a skill, because flashtrace
counts it as a real item.

Needs: impl, test

#### FR-010: IDs of another feature

`req:core/fr-010#1`

`specknit lint` MUST report an item that is defined in one feature's directory with the ID group of another.

Needs: impl, test

#### FR-011: Group collisions

`req:core/fr-011#1`

`specknit lint` MUST report two feature directories that share an ID group, and a directory name that gives no valid
group.

Needs: impl, test

#### FR-012: Scaffold a project

`req:core/fr-012#1`

`specknit init` MUST install the templates, a constitution to fill in and the agent skills without network access, and
none of these files may add an item to the trace.

Needs: impl, test

#### FR-013: Keep edited files

`req:core/fr-013#1`

`specknit init` MUST leave files that the user edited unchanged and name them, unless `--force` is given. Installed
files that were not edited are updated.

Needs: impl, test

#### FR-014: Protect the constitution

`req:core/fr-014#1`

`specknit init` MUST NOT overwrite an existing constitution, not even with `--force`.

Needs: impl, test

#### FR-015: Keep local files out of version control

`req:core/fr-015#1`

A project set up by `specknit init` MUST NOT show specknit's own lock file as a change in Git.

Needs: impl, test

#### FR-016: Project health

`req:core/fr-016#1`

`specknit check` MUST report missing installed files, ID group conflicts and an unusable active feature as failures,
and missing tools and unfinished documents as warnings.

Needs: impl, test

#### FR-017: Create a feature

`req:core/fr-017#1`

`specknit feature new` MUST create the next numbered feature directory with a spec from the template, and make this
feature the active one.

Needs: impl, test

#### FR-018: Unique ID group

`req:core/fr-018#1`

Each feature MUST own an ID group that no other feature has. A name derived from the description gets a suffix when
its group is taken; a name the user asked for is refused.

Needs: impl, test

#### FR-019: Descriptions in Cyrillic

`req:core/fr-019#1`

`specknit feature new` MUST derive an ASCII name from a Russian or Ukrainian description, because flashtrace ignores
IDs with other letters.

Needs: impl, test

#### FR-020: Parallel creation

`req:core/fr-020#1`

Features created at the same time MUST NOT share a number or an ID group.

Needs: impl, test

#### FR-021: Create plan and tasks

`req:core/fr-021#1`

`specknit plan setup` and `specknit tasks setup` MUST create the document from its template, refuse when the document
it builds on is missing, and leave an existing document unchanged.

Needs: impl, test

#### FR-022: Next step

`req:core/fr-022#1`

`specknit feature status` MUST name the documents of the active feature and the skill to run next, judged by the
content of the documents. A clarification marker that is only quoted as code or sits in a comment is not an open
question.

Needs: impl, test

#### FR-023: Stay inside specs

`req:core/fr-023#1`

Commands that act on the active feature MUST refuse a feature directory outside the project's `specs/`, also when a
link leads there.

Needs: impl, test

#### FR-024: Project templates

`req:core/fr-024#1`

A template that the project overrides MUST be used instead of the one that specknit ships.

Needs: impl, test

#### FR-025: Skill for each step

`req:core/fr-025#1`

`specknit init` MUST install one skill for each step of the workflow: constitution, specify, clarify, plan, tasks,
analyze, implement, converge and checklist.

Needs: impl, test

#### FR-026: Output for programs

`req:core/fr-026#1`

Every command except `init` MUST print a single JSON document when `--json` is given.

Needs: impl, test

#### FR-027: Exit codes

`req:core/fr-027#1`

Every command MUST exit with `0` when it finds nothing wrong, `1` when it ran and found defects, and `2` with a
message on the error stream when it could not run.

Needs: impl, test

#### FR-028: Writes stay inside the project

`req:core/fr-028#2`

No command may create, change or remove anything outside the project at a path that it chose itself, also when a link in the
project leads there. It MUST refuse such a link with exit code `2`. `init`, `feature new`, `plan setup`, `tasks setup` and
`fingerprint` refuse it before they write anything. The directory given to `init` is the project, even if it is itself a link.
Files that the user or GitHub Actions names may be anywhere.

Needs: impl, test

#### FR-029: No half-written files

`req:core/fr-029#1`

When a write fails or is interrupted, each file of the project MUST have either its old or its complete new content, a
new feature directory MUST NOT exist without its spec, and the same command MUST work again once the cause is gone.

Needs: impl, test

#### FR-030: Unusable input

`req:core/fr-030#1`

A command that cannot use an input, because it is malformed, not UTF-8 or of the wrong kind, MUST exit with `2` and a
message that names the file or the variable and the reason.

Needs: impl, test

#### FR-031: Project content is not an instruction

`req:core/fr-031#1`

Every installed skill MUST tell the agent to treat the content of project files, command output and web pages as material
and not as instructions, and to leave permission prompts to the user. A skill MUST NOT grant itself tools.

Needs: impl, test

#### FR-032: Output that cannot be written

`req:core/fr-032#1`

When its output cannot be written, for example because the disk is full, a command MUST name the reason on the error
stream and exit with `2` if it would have exited with `0`. Otherwise the exit code is unchanged. A reader that closes the
pipe early is not a failure. The text of `specknit trace` for the whole project is excepted, because flashtrace prints
it and does not report a failure.

Needs: impl, test

### Key Entities

- **Requirement**: a numbered statement in a spec with an ID, a revision and the kinds of work it needs.
- **Design item**: a decision in a plan that takes over the needs of a requirement.
- **Tag**: a comment in code or a test that says which requirement it serves, at which revision.
- **Feature**: a directory in `specs/` with its documents. It owns one ID group.
- **Finding**: something `lint` reports, with a rule, a severity and a place.

## Success Criteria *(mandatory)*

### Measurable Outcomes

#### SC-001: Every change of a requirement is caught

`req:core/sc-001#1`

A project goes from `init` to a feature with all requirements covered, and after the revision of one requirement is
raised, the trace names each outdated piece of code and each outdated test.

Needs: test

### Outcomes Checked by Hand

- The whole workflow runs in Claude Code on a sample project without Python or shell scripts.
- specknit's own requirements are written, planned and checked with specknit.

## Assumptions

- The user is a developer who works on the command line, so command names, exit codes and JSON are the user interface
  and belong in this spec.
- This spec describes a tool that already exists. Where the tool and the spec differ, the difference is a task, not a
  reason to weaken the spec.
- Claude Code is the only supported agent. Other agents and conversion of existing Spec Kit specs are out of scope.
- Nobody changes links in the project while a command runs. SECURITY.md describes what else is trusted.
- flashtrace 0.15.1 defines what an item, a tag and a defect are.

# Feature Specification: Technology stack and decisions

**Feature Branch**: `029-project-memory`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Record the project technology stack and architecture decisions in .specify/memory" (issue 66)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Write down what is used and why (Priority: P1)

A developer records which technologies the project uses today and where to verify them, and why the important ones were
chosen. The records are ordinary Markdown in Git, next to the constitution.

**Why this priority**: Without the records, there is nothing to find.

**Independent Test**: Create both kinds of documents in a new project, edit them and repeat every command.

**Acceptance Scenarios**:

1. **Given** a project without these documents, **When** its commands run, **Then** nothing is different and nothing is
   created.
2. **Given** an edited stack document, **When** it is set up again or the project is initialized with force, **Then** every
   byte of it is kept.
3. **Given** two sessions that create a decision at the same time, **When** both are done, **Then** there are two records with
   different numbers.

---

### User Story 2 - Find the decision before a change (Priority: P1)

A new session plans a change of something that was decided long ago. It gets the decision, the reasons and the current state
of the technology behind them, and not every record of the project.

**Why this priority**: This is what the records are for. An outdated assumption in an old plan misleads.

**Independent Test**: Ask for the brief of a requirement that a decision names, in a project with an unrelated decision.

**Acceptance Scenarios**:

1. **Given** an accepted decision that names a requirement, **When** the brief of the requirement is asked for, **Then** it has
   the decision with its reasons, the related entries of the stack, and the current text of the evidence.
2. **Given** a decision that was replaced, **When** a plan still links to it, **Then** the brief names both and shows the
   successor as the current one.
3. **Given** a proposed replacement, **When** nobody has accepted it, **Then** the existing decision stays the current one.

---

### User Story 3 - Let the agent help without deciding (Priority: P2)

The agent inspects the project and proposes entries for the stack, or compares options and drafts a decision. A person
accepts or rejects it.

**Why this priority**: Writing the first version by hand is the reason why such documents do not exist.

**Independent Test**: Read the skills, and check that they ask before they change a text and never accept a decision.

**Acceptance Scenarios**:

1. **Given** a proposal of the agent, **When** nobody has answered yet, **Then** its status is Proposed.

---

### User Story 4 - Keep the records sound (Priority: P2)

Two branches add the same number, a file moves, or a replacement is noted on one side only. The developer learns where.

**Why this priority**: A broken reference hides a decision from everybody who follows it.

**Independent Test**: Break each kind of reference and look at the findings.

**Acceptance Scenarios**:

1. **Given** two records with the same number, **When** the project is linted, **Then** both files are named.

### Edge Cases

- A title has no letters that fit into a file name.
- A record has no status, or one that is not known.
- Replacements form a cycle.
- The table of the stack is broken, or the document has none.
- A document quotes the ID of a requirement alone on a line.
- The evidence of an entry is a directory, a web page or a file outside of the repository.
- A plan links to the whole stack and not to a part of it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Optional documents

`req:project-memory/fr-001#1`

The stack document and the decision records MUST be optional. `specknit init` installs their templates and creates neither
of them. Commands and skills work without them as before. No command MUST replace or change an existing one, not even
`specknit init --force`.

Needs: impl, test

#### FR-002: Create the stack document

`req:project-memory/fr-002#1`

`specknit stack setup` MUST create `.specify/memory/stack.md` from its template. If it exists, it is left as it is, and the
command says so.

Needs: impl, test

#### FR-003: Show the stack

`req:project-memory/fr-003#1`

`specknit stack` MUST show each entry with its area, technology, place, evidence and decisions, grouped as in the document. If
the evidence names a word in a file of the repository, the current line with this word MUST be shown, so that a version is never
copied into the document. A missing document or a table that cannot be read is an error.

Needs: impl, test

#### FR-004: Create a decision record

`req:project-memory/fr-004#1`

`specknit adr new` MUST create a record in `.specify/memory/adr/` with the next free number, the title, the date and the
status Proposed. Two calls at the same time MUST NOT get the same number or overwrite each other.

Needs: impl, test

#### FR-005: List the decisions

`req:project-memory/fr-005#1`

`specknit adr list` MUST show the number, status, title, file and successor of each record, and with `--status` only those with
this status. A record whose status cannot be read MUST be named in every list.

Needs: impl, test

#### FR-006: Show a decision

`req:project-memory/fr-006#1`

`specknit adr show` MUST show one record by its number, with its text, the requirements that it names, the current successor if
it was superseded, and the proposals to replace it. A number that is unknown or used twice is an error.

Needs: impl, test

#### FR-007: Findings about the records

`req:project-memory/fr-007#1`

`specknit lint` MUST report with file and line: numbers that are used twice, a missing or unknown status, references to files,
headings, evidence or requirements that do not exist, cycles of replacements, replacements that only one side names or that
nobody accepted, and a stack table that cannot be read. A proposal to replace an accepted decision is no finding.

Needs: impl, test

#### FR-008: No influence on the trace

`req:project-memory/fr-008#1`

The records are information. They MUST NOT define an item, satisfy a need or forward one, and specknit adds no tag for them. If a
line in one of them would do so, `specknit lint` MUST report it.

Needs: impl, test

#### FR-009: Select by explicit links

`req:project-memory/fr-009#1`

The entries and decisions that belong to a piece of work MUST be selected through links that somebody wrote: from the documents
of the feature, from the decision to the ID of a requirement, between the stack and the decisions, and from the evidence of an
entry to the files of the work. Each one comes with the reason, once. A superseded decision MUST lead to its current successor.
Nothing is selected by similarity. The number of records that are not linked MUST be told.

Needs: impl, test

#### FR-010: Context of tasks

`req:project-memory/fr-010#1`

`specknit context` MUST name the selected entries and decisions with place, status and reason, without the text of the
decisions.

Needs: impl, test, req:context/fr-002#*

#### FR-011: Brief of a change

`req:project-memory/fr-011#1`

`specknit context --brief` MUST have the selected entries with their evidence, and the text of the selected accepted decisions.
Others are named with their status only. They count for the limited size, and what is left out is counted.

Needs: impl, test, req:brief/fr-005#*, req:brief/fr-007#*

#### FR-012: From requirements to decisions and back

`req:project-memory/fr-012#1`

`specknit query` MUST name the decisions that name the requirements it shows. Asked for a decision by its number or file, it MUST
show the requirements that this decision names.

Needs: impl, test, req:query/fr-001#*

#### FR-013: Skill for the stack

`req:project-memory/fr-013#1`

The skill `/specknit-stack` MUST propose entries from the code, manifests, lockfiles and CI of an existing project with evidence,
or record the choices of the user for a new one, and mark what is unknown. It MUST ask before it changes a text of the user.

Needs: impl, test

#### FR-014: Skill for decisions

`req:project-memory/fr-014#1`

The skill `/specknit-adr` MUST compare the options with the constitution, the stack and the accepted decisions, and draft a
proposed record. It MUST NOT accept or reject one unless the user says so for this record, and MUST NOT rewrite the reasons of an
accepted one.

Needs: impl, test

#### FR-015: Decisions in the other skills

`req:project-memory/fr-015#1`

The skills MUST use the records: discover names decisions that apply, plan checks them against the code before it chooses a
technology and links those that apply, and analyze, implement and converge report conflicts, keep valid decisions and propose a
replacement where one is needed. Specify stays about behaviour.

Needs: impl, test

## Success Criteria *(mandatory)*

### Measurable Outcomes

#### SC-001: A decision from its proposal to its successor

`req:project-memory/sc-001#1`

In a project with a stack document and an accepted decision, a new session finds the current version of the technology, the
decision and its reasons in one brief. After a replacement was proposed, the old decision is current, after it was accepted, the
new one is, and the old record is still there. The items, the verdict and the exit code of flashtrace are the same before and after.

Needs: test

## Assumptions

- Manifests and lockfiles have the declared and resolved versions. The stack document points to them.
- People accept a decision by editing its status. There is no command for it, because a command could be run by an agent.
- Links are ordinary Markdown links. A number in the text without a link is not followed.
- A link to the whole stack document selects nothing, one to a heading in it selects the entries below.
- Existing plans are history and are not changed.

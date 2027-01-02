# Feature Specification: Large repositories

**Feature Branch**: `046-scale`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Benchmark specknit on large repositories" (issue 107), "Remove quadratic lookups in the gate" (issue 108), and "Remove
the quadratic loops outside of the gate" (issue 172)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know the limits (Priority: P1)

A team with thousands of requirements wants to know whether the gate fits into its pull requests. The maintainer wants to know which step
to improve first.

**Why this priority**: Every optimization of 0.5 is chosen by these numbers.

**Independent Test**: Measure a size with one command, and find the result and the most expensive step in the output.

**Acceptance Scenarios**:

1. **Given** the name of a size, **When** the benchmark runs, **Then** it shows the work, the time and the memory of a full gate and of
   two gates with a base.
2. **Given** the directory of a real project with test results, **When** the benchmark runs, **Then** it shows the same for its full gate.
3. **Given** a size that takes too long, **When** the limit is reached, **Then** the result says that the run was stopped, and after how long.

---

### User Story 2 - Notice when it gets slower (Priority: P1)

A contributor changes how files are read. CI should tell them if the gate now does more work for the same project.

**Independent Test**: Read each report once more, and see the check fail with the count that grew.

**Acceptance Scenarios**:

1. **Given** a change that makes the gate read more, **When** CI runs, **Then** a test fails and names the count, its value and the budget.
2. **Given** a slow computer, **When** CI runs, **Then** the test passes, because no time is part of the budget.

---

### User Story 3 - A verdict in a large repository (Priority: P1)

A team has a package with its own report for each of its 200 services. The gate should take seconds, not minutes.

**Why this priority**: A check that takes minutes is not run before each commit.

**Independent Test**: Measure a workspace and one with four times as many packages, and compare the counts.

**Acceptance Scenarios**:

1. **Given** a workspace with an entry for the report of each package, **When** the number of packages grows by four, **Then** the work grows by
   about four.
2. **Given** the same project, **When** it is evaluated by this version and by the one before, **Then** the verdict and the findings are the same.

### User Story 4 - A large change (Priority: P2)

A team changes a feature with hundreds of requirements at once, or lets an agent work through a plan with thousands of tasks. The answer
should come as fast as for a small one.

**Why this priority**: Only the order of tasks was slow, and only for plans far larger than usual.

**Independent Test**: Run the commands for a feature, and for one with four times as many requirements, cases and tasks, and compare the counts.

**Acceptance Scenarios**:

1. **Given** a change of every requirement of a feature, **When** the feature is four times as large, **Then** `review`, `impact` and
   `context --brief` do about four times the work.
2. **Given** a plan in which each task waits for all before it, **When** `specknit tasks waves` runs, **Then** 2,000 tasks take less than a
   second.

### Edge Cases

- Every task names the same file, or none names a file.
- A prerequisite points forward, or a plan has a cycle.
- One ID tags tests at several places, or one place has the tags of several requirements.
- Several entries of the settings lead to the same report, and it is broken.
- The size has no such name, and is no project either.
- The system does not say how much a process read, or how much memory it had.
- Files cannot be dropped from the memory of the system, so there is no cold start.
- The command crashes, or is killed because the memory is used up.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Sizes

`req:scale/fr-001#1`

One command MUST measure the gate in a generated workspace of a chosen size, or in the project in a chosen directory. Another name is
refused, and the answer lists the sizes. These sizes exist besides the one that the README uses as its example:

| Size | Requirements | Tests | Packages |
|---|---|---|---|
| Small | 100 | 500 | 5 |
| Medium | 1,000 | 10,000 | 50 |
| Large | 10,000 | 100,000 | 200 |
| Stress | 50,000 | 500,000 | 500 |

Needs: impl, test

#### FR-002: Always the same workspace

`req:scale/fr-002#1`

A size MUST always give the same sources, specifications and reviews. In the generated workspace, everything is linked, passed and
reviewed, so the gate passes and does all of its work.

Needs: impl, test, req:gate/fr-001#*

#### FR-003: Counts

`req:scale/fr-003#1`

A measurement MUST count the evaluated requirements, the reports, the parsed files, the bytes read and the allocations of an evaluation,
and the most memory in use. A second measurement of the same project gives the same counts, except for differences of less than one
percent.

Needs: impl, test

#### FR-004: Budget

`req:scale/fr-004#1`

The counts of the size Small MUST stay within a budget that is part of the repository. The tests fail if one of them is above, and name it.
Who raises the budget gives the reason in the same change.

The code that this is about is the whole gate, so there is only a test.

Needs: test

#### FR-005: Runs that do not end

`req:scale/fr-005#1`

A run that takes longer than a limit MUST be stopped. The result then says that it was not completed, and why. The same is true if the
command ends without a report.

Needs: impl, test

#### FR-006: Work in proportion

`req:scale/fr-006#1`

An evaluation MUST read and parse each report once, however many entries of the settings lead to its directory. The work for a report, for a tagged test
and for a traced file MUST NOT grow with the number of the others, so a project of four times the size needs about four times the bytes and
allocations.

Needs: impl, test

#### FR-007: Every place counts

`req:scale/fr-007#1`

If one ID tags tests at several places, each of these tests MUST count for its requirement, and a finding names the place that it is about. If
one place has the tags of several requirements, the test MUST count for each of them.

Needs: impl, test

#### FR-008: Large changes

`req:scale/fr-008#1`

The work of `review`, `impact`, `context --brief`, `scenarios` and `edges` for a requirement, a link, a tag or an edge case MUST NOT grow with the
number of the others, so a change of four times the size needs about four times the bytes and allocations.

Needs: impl, test

#### FR-009: Large plans

`req:scale/fr-009#1`

The commands of `specknit tasks` MUST NOT keep or compare all pairs of tasks that wait for each other, so a plan with four times as many
tasks needs about four times the memory and allocations. What the output lists for each pair, such as a shared file, still takes its place.

Needs: impl, test

#### FR-010: Partition comparison

`req:scale/fr-010#1`

The manual nextest benchmark MUST compare two and three hash partitions with an unpartitioned run
of the same commit, both with independent builds and with a shared archive. Missing or duplicate
executions, different fingerprints and changes to skips, failures or retries MUST fail the comparison.

Needs: impl, test

#### FR-011: One result from several machines

`req:scale/fr-011#1`

CI MAY run the Rust tests in parts on several machines. Before specknit is checked with itself, the parts MUST be joined
into one report with the outcome of every test, including failures, retries and skips. They MUST be refused, without
writing a report, if a part is missing or there twice, if the parts are about different commits or list different tests,
or if a test ran in no part or in two.

Needs: impl, test

#### FR-012: Evidence from several machines

`req:scale/fr-012#1`

If the parts collect execution evidence, it MUST be joined together with their reports, so that each attempt is measured as if all tests
had run on one machine. The result MUST still tell from which run each attempt is. The parts MUST be refused, without writing a result, if
the evidence of an attempt is missing, there twice, or of a run, test or attempt that the report of its part does not have.

Needs: impl, test

#### FR-013: An independent run

`req:scale/fr-013#1`

Each night, CI MUST run all Rust tests of one commit once more, on one machine and without instrumentation, and compare what the gate says
about both runs. It MUST fail if the two reports differ, if one is missing, or if one is not that of a gate that passed.

Needs: impl, test

### Key Entities

- **Size**: the number of packages, and of requirements and tests in each.
- **Counts**: work that does not depend on the computer.
- **Budget**: the highest allowed counts.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- `benches/README.md` has the results of all sizes, of this repository and of the Turborepo example, with the computer and the
  commit they are from.
- It names the most expensive steps of Medium and Large, and how long a full gate should take.

## Assumptions

- Time is measured, published and not checked, because the computers of CI differ.
- A generated workspace is uniform. Real projects have fewer, larger and stranger files, which is why two of them are measured as well.
- A bit for each pair of tasks is left in `ready` and `graph`: 8 MB for 8,000 tasks. It is far below the text of the tasks.
- Comparisons in memory are not counted, because that needs a counter in each search. The profile in `benches/README.md` shows them, and
  the benchmark times every command for a large change.
- What is read is kept only until the end of the command. Keeping it for the next one is a question of its own (issue 110).

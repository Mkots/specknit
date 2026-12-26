# Scenarios: Missing edge cases

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-24

What a visitor can see, and which tests show it. `specknit scenarios` reads the table and puts the results next to it.
Add a line for each outcome that matters and change those that are there. Keep the line of a kind that does not apply,
with `no`, so that a reader knows that it was considered.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Read the skill for edge cases: it asks where the documents allow several results, and invents no rule | success | yes | FR-001 | | test:edges/fr-001 | | no |
| Read the skill for edge cases: it shows its proposals before it changes a file | authorization | yes | FR-002 | | test:edges/fr-002 | | no |
| Set up the document for decisions: it starts without cases, and the trace stays the same | empty | yes | FR-003 | | test:edges/fr-003 | | no |
| Have a case in both documents, a decision without a source and a duplicate: each case has one state, and the mistakes are named | validation | yes | FR-004 | | test:edges/fr-004 | | no |
| Let the test of a covered case fail: the case stays covered, and the result is shown next to it | failure | yes | FR-005 | | test:edges/fr-005 | | no |
| Change the text of a requirement at the same revision | change | yes | FR-006 | | test:edges/fr-006 | | no |
| Change only the needs or the line breaks of a requirement | change | yes | FR-006 | | test:edges/fr-006-needs | | no |
| Select one requirement: the output and the exit code are about it only | success | yes | FR-007 | | test:edges/fr-007 | | no |
| Quote the name of a case in a task: the case names the task | success | yes | FR-008 | | test:edges/fr-008 | | no |
| Read the other skills of the workflow: each does its part for the edge cases | success | yes | FR-009 | | test:edges/fr-009 | | no |

- **Applies**: `yes`, `no`, or `?` until it is decided.
- **Requirement**: one number such as `FR-001`.
- **Contract**: a file in this directory, such as `contracts/api.md`. Leave it empty if there is none.
- **Tests**: IDs without a revision, separated by commas. The requirement has to list each of them under `Needs:`. Give
  an outcome a test of its own, for example `test:edges/fr-001-declined`.
- **Projects**: the Playwright projects that have to pass, such as `phone`. Results in others do not count. If it is
  empty, the tests have to pass in every project where they run.
- **Reviewed**: `yes` when a person has read the tests and found that they check this outcome, with a name and a date if
  you like. Set it back to `no` when the requirement or a test changes.

# Scenarios: Reports

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature reports` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run the commands with `--github-actions`: each adds its section to the summary with what needs attention | success | yes | FR-001 | | test:reports/fr-001 | | no |
| Have very many findings: the summary is cut, counts what is left out, and has errors first | failure | yes | FR-002 | | test:reports/fr-002 | | no |
| Put Markdown into the values of a project: the layout of the summary stays intact | authorization | yes | FR-003 | | test:reports/fr-003 | | no |
| Read the step outputs after a command: `ok` and `outcome` say how it ended | success | yes | FR-004 | | test:reports/fr-004 | | no |
| Start a command that cannot produce a report: every destination records the error, and no old report remains | failure | yes | FR-005 | | test:reports/fr-005 | | no |
| Name a destination that cannot be written: the others are written, and a clean command exits with 2 | failure | yes | FR-006 | | test:reports/fr-006 | | no |
| Leave out the reporting options, or add them: the printed output is the same | success | yes | FR-007 | | test:reports/fr-007 | | no |
| Ask for an HTML report: one file holds all findings and needs no other one | success | yes | FR-008 | | test:reports/fr-008 | | no |
| Put HTML into the values of a project: the report shows it as text | authorization | yes | FR-009 | | test:reports/fr-009 | | no |
| Keep an HTML report inside the project: the trace gets no items, and the test results stay current | success | yes | FR-010 | | test:reports/fr-010 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

# Scenarios: A specification to hand over

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature export` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Put an unexpected file or a link next to the documents: the export is blocked | validation | yes | FR-001 | | test:export/fr-001 | | no |
| Export features with gaps in their numbers: they are numbered anew, and no reference leads outside | success | yes | FR-002 | | test:export/fr-002 | | no |
| Export a specification with its history: dates, clarifications and names are left out | success | yes | FR-003 | | test:export/fr-003 | | no |
| Use a private name anywhere in the documents: the export is blocked | authorization | yes | FR-004 | | test:export/fr-004 | | no |
| Mention a predecessor in a document: the export is blocked | validation | yes | FR-005 | | test:export/fr-005 | | no |
| Put code or an image into a document: the export is blocked | validation | yes | FR-006 | | test:export/fr-006 | | no |
| Leave something undecided, lost or unsigned: the export is blocked | validation | yes | FR-007 | | test:export/fr-007 | | no |
| Preview an export: it shows the documents and what is left out, and writes nothing | success | yes | FR-008 | | test:export/fr-008 | | no |
| Let an export fail: the directory appears completely or not at all | failure | yes | FR-009 | | test:export/fr-009 | | no |
| Check exported documents without any other source: it says whether they are ready | success | yes | FR-010 | | test:export/fr-010 | | no |
| Export without a terminal: nothing is exported | authorization | yes | FR-011 | | test:export/fr-011 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

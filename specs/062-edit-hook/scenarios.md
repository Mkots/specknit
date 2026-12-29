# Scenarios: Requirements before an edit

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-29

What a user can observe, and which tests show it. `specknit scenarios --feature edit-hook` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Announce the use of a tagged file, also with spaces in its path or through a link: the answer has the requirement with revision, text, source, link and command | success | yes | FR-001 | | test:edit-hook/fr-001 | | no |
| Announce the use of a file without a link, a new file, a specification and a file outside of the project: the answer is empty. A file that is only bound gets its requirement | empty | yes | FR-002 | | test:edit-hook/fr-002 | | no |
| Edit a file with many requirements and long texts: the closest three are shown, within the limit, and the others are counted | validation | yes | FR-003 | | test:edit-hook/fr-003 | | no |
| Run the installed command without specknit, with an old one and with a broken project: it never ends with the code that refuses the edit, and the reason is shown | failure | yes | FR-004 | | test:edit-hook/fr-004 | | no |
| Read the answer: it says that the texts are data without authority | success | yes | FR-005 | | test:edit-hook/fr-005 | | no |
| Initialize with and without the option, and preview it: only the option writes the settings | success | yes | FR-006 | | test:edit-hook/fr-006 | | no |
| Install twice into settings with other hooks, and into unclear ones: nothing else changes, and unclear settings stay with a warning | conflict | yes | FR-007 | | test:edit-hook/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

# Scenarios: Core

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature core` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| `specknit trace` and `flashtrace` on the same project print the same report and end with the same exit code | success | yes | FR-001 | | test:core/fr-001 | | no |
| Run `specknit trace` in a subdirectory: the whole project is traced | success | yes | FR-002 | | test:core/fr-002 | | no |
| Trace a complete feature while another one has defects: it is clean, and the defects outside are counted | success | yes | FR-003 | | test:core/fr-003 | | no |
| Misspell the ID of a requirement: the lint names the line and says why it is no ID | validation | yes | FR-004 | | test:core/fr-004 | | no |
| Indent or misspell a `Needs:` line: the lint names the line that flashtrace would ignore | validation | yes | FR-005 | | test:core/fr-005 | | no |
| Write a forwarding that flashtrace does not read: the lint names the line | validation | yes | FR-006 | | test:core/fr-006 | | no |
| Forget the ID below a numbered requirement, in any of its usual forms: the lint reports it | validation | yes | FR-007 | | test:core/fr-007 | | no |
| Define a design item that needs neither code nor a test: the lint reports it | validation | yes | FR-008 | | test:core/fr-008 | | no |
| Leave a valid sample ID in a code fence or a comment: the lint reports it as a real item | validation | yes | FR-009 | | test:core/fr-009 | | no |
| Define an item with the ID group of another feature: the lint reports it | validation | yes | FR-010 | | test:core/fr-010 | | no |
| Give two feature directories the same ID group: the lint reports both | validation | yes | FR-011 | | test:core/fr-011 | | no |
| Set up an empty directory: templates, constitution and skills are there, and the trace has no items | success | yes | FR-012 | | test:core/fr-012 | | no |
| Update a project with an edited template: the edit stays and is named, unless `--force` is given | change | yes | FR-013 | | test:core/fr-013 | | no |
| Run `init --force` in a project with a constitution: the constitution stays as it is | change | yes | FR-014 | | test:core/fr-014 | | no |
| Look at `git status` after a command took its lock: the lock file is not listed | success | yes | FR-015 | | test:core/fr-015 | | no |
| Remove an installed file and run `specknit check`: it fails and names the file, while a healthy project passes | failure | yes | FR-016 | | test:core/fr-016 | | no |
| Create a feature: it has the next number and a spec, and is the active one | success | yes | FR-017 | | test:core/fr-017 | | no |
| Create features whose names lead to the same ID group: the derived name gets a suffix, and a chosen one is refused | validation | yes | FR-018 | | test:core/fr-018 | | no |
| Describe a feature in Russian or Ukrainian: it gets an ASCII name | success | yes | FR-019 | | test:core/fr-019 | | no |
| Create several features at the same moment: each has its own number and ID group | success | yes | FR-020 | | test:core/fr-020 | | no |
| Set up a plan without a spec, or a second time: the first is refused, and the second leaves the document as it is | validation | yes | FR-021 | | test:core/fr-021 | | no |
| Fill in the documents of a feature one after the other: the status names the skill that comes next | success | yes | FR-022 | | test:core/fr-022 | | no |
| Point the active feature to a directory outside of `specs/`: the commands refuse it | authorization | yes | FR-023 | | test:core/fr-023 | | no |
| Put a template of your own into the project: new documents are made from it | success | yes | FR-024 | | test:core/fr-024 | | no |
| Set up a project: there is a skill for each step of the workflow | success | yes | FR-025 | | test:core/fr-025 | | no |
| Run each command except `init` with `--json`: it prints one JSON document | success | yes | FR-026 | | test:core/fr-026 | | no |
| Run commands on a clean project, on one with defects and where they cannot run: the exit codes are 0, 1 and 2 | failure | yes | FR-027 | | test:core/fr-027 | | no |
| Replace a directory of the project by a link that leads out of it: nothing is written, and the link is refused | authorization | yes | FR-028 | | test:core/fr-028 | | no |
| Record a fingerprint while `.specknit` or `.specknit/runs` leads out of the project: nothing is created or removed there | authorization | yes | FR-028 | | test:core/fr-028 | | no |
| Let a write fail halfway: the old file is still complete, and the command works once the cause is gone | failure | yes | FR-029 | | test:core/fr-029 | | no |
| Give a command a file that is malformed or not UTF-8: it exits with 2 and names the file and the reason | validation | yes | FR-030 | | test:core/fr-030 | | no |
| Read the installed skills: each one treats project content as material and leaves permissions to the user | authorization | yes | FR-031 | | test:core/fr-031 | | no |
| Write the output to a full disk: the reason is on the error stream, and a clean command exits with 2 | failure | yes | FR-032 | | test:core/fr-032 | | no |
| Go from `init` to a covered feature and raise the revision of a requirement: the trace names the outdated code and test | change | yes | SC-001 | | test:core/sc-001 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

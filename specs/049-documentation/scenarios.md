# Scenarios: Documentation

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature documentation` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Open the documentation: every file is a page with its heading, and in the navigation once | success | yes | FR-001 | | test:documentation/fr-001 | | no |
| Follow the links in the Markdown files: each leads to a file or a section that exists | success | yes | FR-002 | | test:documentation/fr-002 | | no |
| Follow the links on the website: they lead to pages, and to files on GitHub | success | yes | FR-002 | | test:documentation/fr-002-page | | no |
| Follow an old link to a section of the README: it still leads on | success | yes | FR-003 | | test:documentation/fr-003 | | no |
| Try the examples of the documentation: the commands and settings are accepted, and the output is real | success | yes | FR-004 | | test:documentation/fr-004 | | no |
| Trace this repository: the samples in the documentation are no items | success | yes | FR-005 | | test:documentation/fr-005 | | no |
| Read a page about something new: it names the current release and what is not released | success | yes | FR-006 | | test:documentation/fr-006 | | no |
| Search the documentation: the page is found | success | yes | FR-007 | | test:documentation/fr-007 | | no |
| Read the documentation without JavaScript, on a phone or with a screen reader: every page is usable | success | yes | FR-008 | | test:documentation/fr-008 | | no |
| Read the README: it is short and lists each command once | success | yes | FR-009 | | test:documentation/fr-009 | | no |
| Find a page with a search engine: its title says what it is about without the navigation | success | yes | FR-010 | | test:documentation/fr-010 | | no |
| Read the text below the title: it consists of whole sentences and is not cut off | success | yes | FR-010 | | test:documentation/fr-010-description | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

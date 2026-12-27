# Feature Specification: Documentation

**Feature Branch**: `049-documentation`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Move the documentation into the repository and publish it on the website" (issue 119)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find out how something works (Priority: P1)

Somebody who uses specknit wants to know how one part of it works. They find one page about it, by the navigation, by the search or by a
search engine, and it is true for the version that they have.

**Why this priority**: It is the reason for the documentation.

**Independent Test**: Open the documentation, search for the name of a command, and follow the first result.

**Acceptance Scenarios**:

1. **Given** the documentation, **When** the reader searches for the name of a command, **Then** a page that describes it is among the
   results.
2. **Given** a page with something that no release has yet, **When** the reader opens it on the website, **Then** the page says so in
   front of that part.
3. **Given** a link to a section of the README from before, **When** the reader follows it, **Then** they get to the link to its
   new page.

---

### User Story 2 - Change the documentation with the code (Priority: P2)

Somebody changes a command. They change its page in the same pull request, and learn from a failed test what they forgot.

**Why this priority**: Without it, the documentation falls behind the program again.

**Independent Test**: Rename an option in a page, and run the tests.

**Acceptance Scenarios**:

1. **Given** a page with a command that does not exist, **When** the tests run, **Then** they fail and name the page and the command.
2. **Given** a page with a link to a section that was renamed, **When** the tests run, **Then** they fail and name the link.
3. **Given** a new page that nobody added to the navigation, **When** the tests run, **Then** they fail and name the page.

### Edge Cases

- A page explains an ID with a sample: the sample is no item of this repository (`req:documentation/fr-005`).
- A link leads to a file that is no page, such as the constitution: on the website it leads to GitHub (`req:documentation/fr-002`).
- A command in a page has a placeholder or a comment: they are no part of the check (`req:documentation/fr-004`).
- JavaScript is turned off: all pages can be read and reached, and only the search is missing (`req:documentation/fr-008`).

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One home for each subject

`req:documentation/fr-001#1`

The documentation MUST be the Markdown files in `docs/`, and each of them MUST be a page of the website below `/specknit/docs/` with the
heading of the file as its title. The navigation MUST contain every page once. The pages MUST be readable on GitHub as well.

Needs: impl, impl:documentation/fr-001-order, test

#### FR-002: Links that work

`req:documentation/fr-002#1`

Each relative link in the documentation, in the README, in `CONTRIBUTING.md` and in `SECURITY.md` MUST lead to a file or a section that
exists. On the website, a link to another page MUST lead to that page, and a link to another file of the repository to this file on GitHub.

Needs: impl, test, test:documentation/fr-002-page

#### FR-003: Old addresses

`req:documentation/fr-003#2`

The address of each section that the README of version 0.3.0 had MUST still lead to a place in the README: to the section, or to the link to
the page that has its text now.
There is nothing to implement, so there is only a test.

Needs: test

#### FR-004: Examples that work

`req:documentation/fr-004#1`

Each `specknit` command in the documentation MUST be one that the program accepts. Each example of `specknit.toml` MUST be accepted. Each output that is shown MUST consist of lines that specknit prints for a project like the one described, in the same order;
lines may be left out. There is nothing to implement, so there is only a test.

Needs: test

#### FR-005: Samples are no requirements

`req:documentation/fr-005#1`

IDs and tags in the documentation MUST NOT appear in the trace of this repository, and MUST NOT need a different spelling for that.
What hides them is a line in `.ignore`, so there is only a test.

Needs: test

#### FR-006: Which release a page is about

`req:documentation/fr-006#1`

Each page of the website MUST name the current release. A part of a page that starts with a line `*Since VERSION.*` MUST be marked as not
released if that version is newer than the current release.

Needs: impl, impl:documentation/fr-006-page, test

#### FR-007: Found by a search

`req:documentation/fr-007#1`

The website MUST offer a search over all pages of the documentation. Each page MUST have a title, a description and a canonical address of
its own, and MUST be in the sitemap.

Needs: impl, test

#### FR-008: For everyone

`req:documentation/fr-008#1`

The pages MUST load nothing from another host and set no cookies. They MUST have no violation of WCAG 2.2 level A and AA that an
automated check finds, and MUST NOT scroll sideways as a whole from a width of 320 CSS pixels. Without JavaScript, all texts MUST be
readable and all pages reachable by the navigation.

Needs: impl, test

#### FR-009: A short README

`req:documentation/fr-009#1`

The README MUST have at most 250 lines. It MUST say what specknit does, show the output for a stale requirement, and have the installation,
a quick start, the example, and a link to the documentation. It MUST list each command once, in the area where the help shows it, and say since
which version there is a command if `docs/reference/commands.md` says it. There is nothing to implement, so there is only a test.

Needs: test

#### FR-010: Understood in a list of results

`req:documentation/fr-010#1`

The title that a page has for search engines, tabs and previews of links MUST say what the page is about to somebody who does not see the
navigation. It MAY differ from the heading of the page, which stays as it is in the file. The description MUST consist of whole sentences
from the start of the first paragraph, and MUST have as many of them as fit into 160 characters, but at least one.

Needs: impl, impl:documentation/fr-010-description, test, test:documentation/fr-010-description

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **One place**: a change of a command needs a change of one page.
- **Freshness**: a merged change is online within 10 minutes, as for the landing page (`req:site/fr-012`).

## Assumptions

- The documentation is in English, like the README.
- There is one version of the pages. A second copy for each release would double every page in the search, and the marks tell the two apart.
- Visits of the documentation are not counted, so its pages have no banner that asks for consent.
- The wiki is a repository of its own. Its pages become links to the website, which no test here can check.
- The README of the npm package is a text of its own, see [its specification](../018-npm/spec.md).
- The edge cases above were decided by the author of this specification and not one by one with the owner, so there is no `edges.md`.

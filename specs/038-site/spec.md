# Feature Specification: Website

**Feature Branch**: `038-site`

**Created**: 2026-12-25

**Status**: Implemented

**Input**: User description: "Build the marketing site on GitHub Pages, specified with specknit itself" (issue 86)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Understand specknit within a minute (Priority: P1)

A developer who uses Claude Code follows a link to the page. They see what specknit does, watch it catch a stale requirement, and
copy the command that installs it.

**Why this priority**: It is the reason for the page.

**Independent Test**: Open the page on a phone and on a desktop, read the first screen, and copy the command.

**Acceptance Scenarios**:

1. **Given** a visitor on a phone, **When** the page opens, **Then** they see what specknit does for them and the command to install it
   without scrolling.
2. **Given** the first screen, **When** the visitor presses the button next to the command, **Then** the command is in the clipboard
   and the page says so.
3. **Given** the explanation of how it works, **When** the visitor raises the revision of the sample requirement, **Then** the linked
   code and test are shown as stale.
4. **Given** the first screen, **When** the visitor reads on, **Then** the problem that specknit solves and the way to a first trace come
   before the details of how it works.

---

### User Story 2 - Decide whether it fits (Priority: P2)

The developer knows GitHub Spec Kit and wants to know what is different, what specknit cannot do, and where to read more.

**Why this priority**: Without it, a visitor who is interested has to search the documentation.

**Independent Test**: Read the features and the comparison, and follow each link.

**Acceptance Scenarios**:

1. **Given** the comparison, **When** the developer reads it, **Then** it also names what only Spec Kit offers.
2. **Given** any link on the page, **When** the developer follows it, **Then** its target exists.

---

### User Story 3 - Keep the page current (Priority: P3)

The maintainer changes the page in a pull request. After the merge it is online without further steps, unless a test fails.

**Why this priority**: A page that takes manual work falls behind the tool.

**Independent Test**: Change a text, merge it, and open the page.

**Acceptance Scenarios**:

1. **Given** a change on `main`, **When** the tests of the page pass, **Then** the page is published.
2. **Given** a change on `main`, **When** a test of the page fails, **Then** the published page stays as it is.

### Edge Cases

- JavaScript is turned off or blocked: everything can be read, and nothing is offered that does not work (`req:site/fr-006`).
- The browser refuses access to the clipboard: the page says so and selects the command (`req:site/fr-002`).
- The visitor prefers reduced motion: the terminal shows its result at once (`req:site/fr-004`).
- A screen of 320 CSS pixels, which is also a desktop at 400% zoom (`req:site/fr-009`).
- The output of specknit changes in a later version: a test names the lines that are no longer true (`req:site/fr-003`).
- The browser refuses access to its storage: the answer to the banner counts for this visit, and the page asks again on the next one
  (`req:site/fr-014`).
- A section is renamed in the documentation that the page links to: a test names the link (`req:site/fr-008`).

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: First screen

`req:site/fr-001#3`

The first screen MUST say what the visitor gains from specknit, name its category, and show the command `npm install -g specknit`. All three
MUST be visible without scrolling on a screen of 360 by 740 and of 1280 by 720 CSS pixels. Next to the command, the page MUST lead to the
example project and to the releases, and say that there are skills for Claude Code and that the checks work without them.

Needs: impl, test

#### FR-002: Copy the command

`req:site/fr-002#1`

A button MUST copy the command to the clipboard, and the page MUST confirm it in a way that a screen reader announces. If the
browser refuses, the page MUST say so and select the command, so that the visitor can copy it by hand.

Needs: impl, test

#### FR-003: Real output

`req:site/fr-003#2`

The terminal on the page MUST show two runs of `specknit trace` in the example project of this repository: first as the project is, where
everything is linked, then after the revision of a requirement was raised from 1 to 2, where specknit finds what is stale. The change
between the runs MUST be shown, and MUST NOT look like output. Each line of output MUST be one that specknit prints. Lines may be left out,
and the page MUST say that the output is real and abridged.

Needs: impl, test, test:site/fr-003-page

#### FR-004: Calm animation

`req:site/fr-004#1`

The terminal MUST play its lines once and then stand still, without moving the content around it. For visitors who prefer reduced
motion, it MUST show all lines at once.

Needs: impl, test

#### FR-005: How a stale requirement is caught

`req:site/fr-005#1`

The page MUST show a requirement with its code and its test. The visitor MUST be able to switch the requirement between revision 1
and 2. At revision 1 all three are shown as linked. At revision 2 the code and the test are shown as stale, in words and not only
by color.

Needs: impl, test

#### FR-006: Without JavaScript

`req:site/fr-006#1`

Without JavaScript, all texts MUST be readable, the switch of the revision MUST work, and the button that copies the command MUST
NOT be shown.

Needs: impl, test

#### FR-007: Features and comparison

`req:site/fr-007#3`

The page MUST present between four and six features, each with a link to its documentation. It MUST compare specknit with GitHub
Spec Kit, name at least one thing that only Spec Kit offers, and say when the comparison was checked. It MUST say that Claude Code is
the only agent with skills and that the checks need no agent, with a link to the guide for that, that specknit is before version 1.0, and that a passing gate means a satisfied policy and does not prove that the tests are good.

Needs: impl, impl:site/fr-007-comparison, test

#### FR-008: Links that work

`req:site/fr-008#2`

The page MUST link to the documentation, the package on npm, the releases and the repository. Links inside the site MUST work below the path
`/specknit/`. A link to a file or a section in this repository MUST lead to one that exists.

Needs: impl, test

#### FR-009: Small screens

`req:site/fr-009#1`

From a width of 320 CSS pixels, the page MUST NOT scroll sideways as a whole, and no text MUST be cut off.

Needs: impl, test

#### FR-010: Accessible

`req:site/fr-010#1`

The page MUST have no violation of WCAG 2.2 level A and AA that an automated check finds, at both revisions of the sample.
Everything that a pointer can do MUST be possible with the keyboard, with a visible focus.

Needs: impl, test

#### FR-011: No third parties without consent

`req:site/fr-011#2`

Until the visitor has allowed the analytics, and after they declined, the page MUST load nothing from another host and MUST set no
cookies.

Needs: impl, test

#### FR-012: Publication

`req:site/fr-012#1`

A change of the page on `main` MUST be published without manual steps, and only if the tests of the page passed for the same
build. Pull requests MUST run the same tests and MUST NOT publish. Only the workflow itself shows this, so there is no automated test.

Needs: impl

#### FR-013: Samples are no requirements

`req:site/fr-013#1`

The sample requirement IDs on the page MUST NOT appear in the trace of this repository. There is nothing to implement, so there is
only a test.

Needs: test

#### FR-014: Consent

`req:site/fr-014#1`

On the first visit, a banner MUST ask whether the visit may be counted. Declining and allowing MUST take the same effort and look
alike. The banner MUST say that the analytics of Google set cookies, and lead to a description of the data. It MUST NOT cover what
`req:site/fr-001` promises, nor the element that has the keyboard focus. The page MUST remember the answer, and the visitor MUST be able
to change it at any time. Without JavaScript nothing is counted, so there is no banner.

Needs: impl, test

#### FR-015: Analytics

`req:site/fr-015#1`

After the visitor allowed it, the page MUST count this visit and later ones with Google Analytics, with advertising features turned
off. Its cookies MUST be limited to this page and to six months. If the visitor withdraws the consent, counting MUST stop at once in
all open tabs, and the cookies MUST be removed.

Needs: impl, test

#### FR-016: Privacy

`req:site/fr-016#1`

The page MUST say, also without JavaScript, what Google receives if the visitor allows the analytics, how long the cookies stay, and what
is stored if the visitor declines. It MUST lead to the explanation by Google.

Needs: impl, test

#### FR-017: Verification

`req:site/fr-017#1`

The page MUST carry the code with which Google Search Console confirms who owns the site. The code stays, because Google checks it again.

Needs: impl, test

#### FR-018: Problem and solution

`req:site/fr-018#1`

Directly after the first screen, the page MUST name the problems that specknit solves, each together with what specknit does about it.

Needs: impl, test

#### FR-019: Way to the first trace

`req:site/fr-019#1`

Before it explains how specknit works, the page MUST show the way to a first trace, once in a repository of the visitor and once in the
example project. Each command and each skill it names MUST exist, and the skills MUST be in an order that works. The commands for the
example MUST be complete, so that they can be copied together.

Needs: impl, test

#### FR-020: Low barrier

`req:site/fr-020#1`

Next to the way to the first trace, the page MUST say how much specknit changes in a project, how to get rid of it, and what applies to a
project that uses Spec Kit already, including the directory that both share.

Needs: impl, test

#### FR-021: One promise

`req:site/fr-021#1`

The page, the README and the README on npm MUST have the same headline, the same sentence below it and the same category. The description of
the page, of the crate, which is the first line of `specknit --help`, and of the npm package MUST name this category, too.

Needs: impl, test

#### FR-022: The states of a feature

`req:site/fr-022#1`

The page MUST show one feature in six states: everything is current, the revision was raised, the tags were updated, a test failed, the test
passed while the review is outdated, and the review was renewed. For each state, it MUST show the lines of the requirement, the code and the
test, and what `specknit trace`, `specknit verify` and `specknit gate` print for them. Each line of output MUST be one that specknit prints;
lines may be left out and paths shortened, and the page MUST say so. The page MUST name the rule of the policy that demands current reviews.

The visitor MUST be able to go through the states with a pointer and with the keyboard. Without JavaScript, all states MUST be shown one after
the other.

Needs: impl, impl:site/fr-022-page, test, test:site/fr-022-page

#### FR-023: Preview of a link

`req:site/fr-023#1`

A link to the page or to a page of the documentation MUST carry what chats and social networks need to show a large picture: the complete
address of an image that the website serves, its size, and a text that describes it.

Needs: impl, test

#### FR-024: Video

`req:site/fr-024#1`

The page MUST offer a short video in which specknit finds code and a test that were made for an older requirement. The video MUST NOT be loaded
before the visitor asks for it. One action with a pointer or the keyboard MUST start it. The page MUST say how long it is and that it has no
sound, and describe in words what it shows. Without JavaScript, the same action MUST open the video on its own.

Needs: impl, test

### Key Entities

- **Sample requirement**: the greeting of the example project in `examples/turborepo`, with its code and its test.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **First impression**: a visitor finds the purpose and the installation without scrolling.
- **Weight**: the page and everything it loads is below 300 KB.
- **Freshness**: a merged change is online within 10 minutes.

## Assumptions

- The page is in English, like the README.
- It is one page. The documentation has pages of its own, see [its specification](../049-documentation/spec.md).
- It has a dark appearance only, as the design that it follows by default.
- The accent color `#FA2F31` and the icon, a ball of yarn, were chosen by the owner.
- The owner chose Google Analytics. How long Google keeps the data is a setting there, and no requirement of the page.
- There are no logos of users, testimonials or sponsors, as there are none to show.
- The description and the social preview of the repository are settings of GitHub, which no test here can check.
- Links to other websites are checked by hand, because a test that depends on them would fail for reasons of its own.
- The edge cases above were decided by the author of this specification and not one by one with the owner, so there is no `edges.md`.

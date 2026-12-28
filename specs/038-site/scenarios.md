# Scenarios: Website

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature site` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Open the page on a phone and on a desktop: the gain, the category and the command are visible without scrolling | success | yes | FR-001 | | test:site/fr-001 | | no |
| Copy the command, and then with a browser that refuses: the page confirms it, or selects the command | success | yes | FR-002 | | test:site/fr-002 | | no |
| Compare the terminal of the page with specknit: each line of output is one that specknit prints | success | yes | FR-003 | | test:site/fr-003 | | no |
| Read the terminal on the page: it shows both runs, the change between them and that they are abridged | success | yes | FR-003 | | test:site/fr-003-page | | no |
| Watch the terminal, also with reduced motion: it plays once without moving the content, or shows all lines at once | success | yes | FR-004 | | test:site/fr-004 | | no |
| Switch the requirement to revision 2: its code and its test are shown as stale, in words | change | yes | FR-005 | | test:site/fr-005 | | no |
| Open the page without JavaScript: the texts and the switch work, and there is no button to copy | success | yes | FR-006 | | test:site/fr-006 | | no |
| Read the features and the comparison: the limits of specknit are named | success | yes | FR-007 | | test:site/fr-007 | | no |
| Follow every link of the page: each leads somewhere | success | yes | FR-008 | | test:site/fr-008 | | no |
| Open the page with a width of 320 pixels: nothing is cut off or scrolls sideways | mobile | yes | FR-009 | | test:site/fr-009 | | no |
| Use the page with the keyboard, and check it automatically: the focus is visible, and there is no violation | keyboard | yes | FR-010 | | test:site/fr-010 | | no |
| Open the page without consent: nothing is loaded from another host, and there are no cookies | authorization | yes | FR-011 | | test:site/fr-011 | | no |
| Trace this repository: the samples on the page are no items | success | yes | FR-013 | | test:site/fr-013 | | no |
| Open the page for the first time: a banner asks, and the answer is remembered and can be changed | authorization | yes | FR-014 | | test:site/fr-014 | | no |
| Allow the analytics and withdraw the consent: counting starts and then stops, and the cookies are gone | authorization | yes | FR-015 | | test:site/fr-015 | | no |
| Read what happens to the data, also without JavaScript: the page describes it | success | yes | FR-016 | | test:site/fr-016 | | no |
| Look for the code of Google Search Console: the page has it | success | yes | FR-017 | | test:site/fr-017 | | no |
| Scroll past the first screen: the problems come next, each with an answer | success | yes | FR-018 | | test:site/fr-018 | | no |
| Follow the way to the first trace: its commands and skills exist and are in an order that works | success | yes | FR-019 | | test:site/fr-019 | | no |
| Look for the cost of a try: the page says what changes in a project and how to remove it | success | yes | FR-020 | | test:site/fr-020 | | no |
| Compare the page, the READMEs and the packages: they make the same promise | success | yes | FR-021 | | test:site/fr-021 | | no |
| Compare the states of the feature with specknit: each output is real | success | yes | FR-022 | | test:site/fr-022 | | no |
| Go through the six states of a feature on the page: each shows its lines and its output | success | yes | FR-022 | | test:site/fr-022-page | | no |
| Share a link to a page: it carries a picture with its address, size and description | success | yes | FR-023 | | test:site/fr-023 | | no |
| Play the video with the keyboard, and also without JavaScript: it is loaded only then, and its content is described in words | success | yes | FR-024 | | test:site/fr-024 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.

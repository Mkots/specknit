# ADR-0002 — Own the format of test reports and write it with official reporters

**Status** Proposed

**Date** 2026-12-24

**Scope** Test results of Vitest and Playwright

**Supersedes** None

## Context

specknit read the output of the JSON reporters that Vitest and Playwright bring along. Each has a format of its own, which can
change with the runner. Vitest's has no project names and no positions, so tests were matched by their titles, and rows of a table
or tests in a loop could not be verified at all. Both runners know the position, the project and each case, and hand them to
reporters through a public interface.

This rests on two assumptions: the interfaces for reporters stay stable within the supported versions, and projects with Vitest or
Playwright install packages from npm anyway.

## Decision

specknit owns one versioned format, published in [`schemas/`](../../../schemas/README.md). Two npm packages write it,
`@mkots/specknit-vitest` and `@mkots/specknit-playwright`. The executable has one reader for it.

- **The reporters record** what the runner collected and executed. They do not know requirements and decide nothing about them.
- **The executable decides.** It finds the declaration at a tag in the source, joins it with the cases by position, and checks the
  age, the completeness and the outcome.
- **There is no fallback.** The readers of the runners' own JSON are removed in the release that brings the reporters.

## Alternatives

- **Keep the readers next to the new one.** Two ways to the same result would have different rules for what counts, and the weaker
  one would stay in use.
- **JUnit XML from both runners.** It has neither positions nor projects, and no list of what was collected.
- **Let the reporters match the tags.** Verification would need Node.js, and each new runner another implementation of the rules.

## Consequences

- A project needs one more development dependency for each runner, and a line in its configuration.
- The versions of the packages and of the executable are released together. The version of the format changes only when old readers
  would misunderstand a report.
- A runner for another language can write the same format, but still needs a way to find its declarations in the source.
- Look at this again when a runner changes its interface for reporters, or offers a stable report with positions of its own.

## Related requirements

See [the specification of the reporters](../../../specs/030-reporters/spec.md), above all `req:reporters/fr-001` and
`req:reporters/fr-014`.

## References

- [Issue 70](https://github.com/Mkots/specknit/issues/70)
- [Parsing of the source](0001-discover-javascript-tests-with-tree-sitter.md)
- [Vitest](https://vitest.dev/api/advanced/reporters) and [Playwright](https://playwright.dev/docs/api/class-reporter) on reporters

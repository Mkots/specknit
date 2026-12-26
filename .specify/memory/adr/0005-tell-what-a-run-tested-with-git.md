# ADR-0005 — Tell what a run tested with Git

**Status** Proposed

**Date** 2026-12-26

**Scope** Reports of test runs, and how old they are

**Supersedes** None

## Context

Results count only for the code that was tested. Until now, the modification times of files decided. Caches, archives and copies
that keep times made a false pass possible ([issue 98](https://github.com/Mkots/specknit/issues/98)).

A run has to say which content it tested. The reporters run in Node.js without the `specknit` program, there can be one report for
each package of a large repository, and the message has to name the file that differs.

## Decision

A run records the commit that was checked out and, for each file of the project that differs from it, the ID that Git gives to its
content. A reader gets the IDs of all other files from the commit.

## Alternatives

- **One digest of the workspace**, with SHA-256 or BLAKE3, is short. It cannot name the file that differs, and both languages would
  need the same rules for what belongs to it.
- **A digest for each file in each report** needs no Git. With 5,000 files and 40 packages these are 200,000 entries, mostly the same.
- **Signed results** answer another question, who wrote them.

## Consequences

- No new dependency, and a report of a clean checkout has only one line for it.
- Line ends and filters of `.gitattributes` are treated as Git does.
- Projects without Git keep the modification times, with a warning.
- The commit of a run has to be in the repository that reads the report.
- nextest needs its setup scripts, which it calls experimental. Look at this again if they change.

## Related requirements

See [the specification](../../../specs/039-fingerprint/spec.md), above all `req:fingerprint/fr-001` and `req:fingerprint/fr-002`.

## References

- [Git objects](https://git-scm.com/book/en/v2/Git-Internals-Git-Objects)
- [Setup scripts of nextest](https://nexte.st/docs/configuration/setup-scripts/)

# Focused test runs

`specknit tests` plans the tests for the current change in a pnpm workspace, with or without Turborepo:

```sh
specknit tests --base origin/main
```

- It selects packages with changed files and packages with tests for a requirement that changed, or whose code did.
  Packages that only depend on a changed one are listed apart, because they might be affected.
- It prints the commands with the names and scripts of the repository, and the reports that they should write. It does
  not run them.
- It lists changed files without a tag, and recommends the full suite if the scope is uncertain, for example after a
  change in the lock file.
- It shows for each tagged test whether it passed, failed, was skipped, is outdated, or has no result.

The result is always partial and the exit code `0`. After these tests, [`specknit gate --base`](gate.md#only-what-a-change-affects) with the
same revision gives the verdict on what the change affects. Both use the same selection.

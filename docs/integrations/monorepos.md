# Monorepos

A pnpm workspace, with or without Turborepo, is one specknit project: `.specify/`, `specs/` and `specknit.toml` are in
the root. Any package can implement or test a requirement, and the commands give the same result in every directory.

Ignore what the test runners generate, such as `.turbo/`, `test-results/` and the directories of the test reports.
specknit and flashtrace skip what `.gitignore` or `.ignore` hides. `specknit check` names generated directories that are
traced.

In a pull request, [`specknit tests` and `specknit gate --base`](../verification/gate.md#only-what-a-change-affects) take
only the packages that the change affects. CI can run them in [one job for each suite](ci.md#one-job-for-each-suite).

[examples/turborepo](../../examples/turborepo) has an app, a shared package and a package with end-to-end tests. Its [README](../../examples/turborepo/README.md#rules-for-the-setup) has the
rules for the setup, such as no cache for the tests, and CI runs it.

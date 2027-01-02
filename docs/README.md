# Documentation

How to use specknit, from the installation to a gate in CI. The [README](../README.md) says what specknit is for and has a
quick start, and [`examples/turborepo`](../examples/turborepo) is a finished project to look at.

| You want to | Read |
|---|---|
| install or update it | [Installation](getting-started/installation.md), [Upgrading](getting-started/upgrading.md) |
| start small, and take more later | [Modes](getting-started/modes.md) |
| go from an idea to code in Claude Code | [Workflow](getting-started/workflow.md) |
| check requirements without the skills | [Without the skills](guides/without-the-skills.md) |
| understand IDs, revisions and tags | [Requirements and tags](concepts/requirements.md) |
| tag tests in a project with Page Objects and fixtures | [Tagging Vitest and Playwright](guides/tagging-vitest-and-playwright.md) |
| let a linter show that a requirement holds | [A linter as evidence](guides/linter-as-evidence.md) |
| work on tasks with several people or machines | [Claims of tasks](guides/claims.md) |
| bring claimed work to the main branch with a verdict | [Integrate claimed work](guides/integration.md) |
| have somebody else review and sign a change | [Review of a change by somebody else](guides/review-of-a-change.md) |
| show an agent the requirements of a file before it edits it | [Requirements before an edit](guides/edit-hook.md) |
| know what a change affects | [Before and after a change](guides/changes.md) |
| change the text of a requirement | [Changed texts](guides/revisions.md) |
| split, move, replace or withdraw a requirement | [History of requirements](guides/history.md) |
| see where the project stands and what to do next | [Project status](verification/status.md) |
| know whether the requirements still hold | [One gate](verification/gate.md) |
| find tests that were changed to match the code | [Joint changes](verification/joint-changes.md) |
| know whether the behaviour changed with them | [Old tests on new code](verification/old-tests.md) |
| decide how much each requirement needs | [Policies](verification/policies.md) |
| check that in every pull request | [CI](integrations/ci.md) |
| keep an agent from weakening a requirement | [Approvals](security/approvals.md) |
| see whether a change weakens the checks | [Weaker checks](security/weaker-checks.md) |
| look up a command or a setting | [Commands](reference/commands.md), [Configuration](reference/configuration.md) |
| start in a repository that has code and no requirements | [An existing project](guides/existing-project.md) |
| build an existing application again | [From an existing application to a new one](guides/rewrite.md) |

What specknit trusts, runs and writes is in [SECURITY.md](../SECURITY.md), and how to work on specknit itself in
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Which release a page is about

The pages in the branch `main` describe the current release and what comes next. A part that is new has a line such as "Since
0.3.0" in front of it. On the [website](https://mkots.github.io/specknit/docs/), that line says if the version is not released yet.
For an older release, open the directory `docs/` at its tag on GitHub. Up to 0.3.0, the documentation was in the README.

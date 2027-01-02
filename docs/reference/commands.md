# Commands

What each command does, with a link to its description. Each command lists all its options with `--help`.

specknit has three areas. Core is all you need to check a project.

## Core

Check requirements, code and tests. This part works without the skills, and with specs that you write by hand.

| Command | Purpose |
|---|---|
| `specknit status [--base origin/main]` | *Since 0.4.0.* Start here: how far the project is, its problems and the next steps, see [Project status](../verification/status.md) |
| `specknit explain <ID> [--base origin/main]` | *Since 0.4.0.* Everything about one requirement, with a reason for the state of each check, see [One requirement](../verification/status.md#one-requirement) |
| `specknit init [DIR] [--agent claude] [--force]` | Create `.specify/` and the agent skills, or update them. Files you edited are kept unless `--force` is given |
| `specknit init --minimal`, `--standard`, `--strict` or `--existing` | *Since 0.4.0.* Choose how much of specknit the project uses, see [Modes](../getting-started/modes.md) |
| `specknit init --claude-md` | Also tell each Claude Code session about the constitution and the brief, see [A fresh session](../guides/brief.md) |
| `specknit init --hooks` | *Since 0.9.0.* Also show Claude Code the requirements of a file when it reads or edits it, see [Requirements before an edit](../guides/edit-hook.md) |
| `specknit init --dry-run`, `specknit init --diff` | Show what `init` would do, and change nothing, see [Upgrading](../getting-started/upgrading.md) |
| `specknit check [--trusted-base REVISION]` | Report required tools and project health, and the approvals if they are enabled |
| `specknit lint` | Find what flashtrace skips without a word, such as malformed IDs and indented keywords, and broken decision records |
| `specknit trace [--feature X] [-v]` | Run flashtrace over the whole project |
| `specknit verify [--runner NAME] [--source NAME] [--results FILE] [--root DIR]` | Check that the tagged tests passed in the last test run, see [Test results](../verification/test-results.md). The options choose [one report](../verification/test-results.md#one-of-several-reports). `--evidence DIR` adds [what they executed](../verification/rust.md#execution-evidence) |
| `specknit fingerprint [--run-id ID]` | Since 0.4.0. Record which files a run of nextest tests, as its setup script, see [Rust tests](../verification/rust.md) |
| `specknit coverage-files --run-id ID` | Since 0.10.0. List the files with the code of each Rust test's requirements, for the script that exports the [coverage](../verification/rust.md#execution-evidence) |
| `specknit gate [--base origin/main]` | One verdict from links, test results, scenarios, edge cases and reviews, for everything or for what a change affects, see [One gate](../verification/gate.md) |
| `specknit policy diff [--base origin/main]` | *Since 0.4.0.* Show how a change weakens or strengthens the checks themselves, see [Weaker checks](../security/weaker-checks.md) |
| `specknit review [--base origin/main]` | Show which requirements changed and what is linked to them, see [Review a change](../guides/changes.md#review-a-change) |
| `specknit review accept`, `specknit review reject --reason TEXT` with `[--trusted-base origin/main] [--preview]` | Sign your verdict about the change of somebody else, see [Review of a change](../guides/review-of-a-change.md) |
| `specknit review check [--trusted-base origin/main]` | Show who made a change, which reviews it needs and which count. Exits with `1` if one is missing |
| `specknit revision check`, `bump`, `confirm` | *Since 0.4.0.* Find texts that changed without a new revision, and raise or confirm them, see [Changed texts](../guides/revisions.md) |
| `specknit impact --base REVISION`, `--requirement ID` or `--file PATH` | Show what a change can affect, and *since 0.9.0* [tests that changed with the code](../verification/joint-changes.md), see [Before and after a change](../guides/changes.md) |
| `specknit tests [--base origin/main]` | Plan a focused test run in a pnpm workspace, see [Focused test runs](../verification/focused-test-runs.md) |
| `specknit replay plan [--base origin/main]`, `specknit replay evaluate --results DIR [--base origin/main]` | *Since 0.10.0.* Find out with the tests of the base whether the behaviour changed, see [Old tests on new code](../verification/old-tests.md) |
| `specknit query <ID, feature, ADR> [--upstream] [--downstream] [--depth N]`, `specknit query --file PATH` | Show requirements with their code, tests and links, and *since 0.4.0* [what became of them](../guides/history.md), see [Dependencies](../concepts/dependencies.md) |
| `specknit matrix [--feature X] [--html-report FILE]` | Show all requirements in one table, see [Matrix](../verification/matrix.md) |
| `specknit untraced [--path PATH] [--base REVISION] [--strict]` | List source and test files that lead to no requirement, see [Files without a requirement](../guides/files-without-a-requirement.md) |
| `specknit adoption`, `specknit adoption record [--accept-new]` | *Since 0.4.0.* Start in a project whose code is older than its requirements, see [An existing project](../guides/existing-project.md) |
| `specknit scenarios [--feature X]`, `specknit scenarios setup` | Show the outcomes that a visitor can see, with their tests, see [Scenarios](../verification/scenarios.md) |
| `specknit scenarios approve --scenario NAME [--preview]` | Record that you reviewed the tests of an outcome, see [Reviews of scenarios](../verification/scenarios.md#reviews-of-scenarios) |
| `specknit edges [--feature X] [--requirement ID]`, `specknit edges setup` | Show which edge cases are covered, missing or undecided, see [Edge cases](../guides/edge-cases.md) |
| `specknit reporter validate PATH...`, `specknit reporter conformance DIR` or `--list` | *Since 0.4.0.* Check a reporter for another test runner, see [Writing a reporter](../guides/writing-a-reporter.md) |
| `specknit approve FILE... [--secret-key FILE]` | Sign protected files after a review, see [Approvals](../security/approvals.md) |

## Delivery

Specify, plan and build with an agent. The [skills](../getting-started/workflow.md) call these commands.

| Command | Purpose |
|---|---|
| `specknit feature new <description> [--short-name X]` | Create `specs/NNN-name/spec.md` with its own ID group |
| `specknit feature status [--feature X]` | Show a feature, its documents and the next step |
| `specknit plan setup`, `specknit tasks setup` `[--feature X]` | Create the document from its template |
| `specknit tasks ready`, `specknit tasks waves`, `specknit tasks graph [--mermaid]` `[--feature X]` | Show which tasks can run together and in which order, see [Order of tasks](../guides/order-of-tasks.md) |
| `specknit tasks ready --all`, `specknit tasks waves --all` | The same for the tasks of all features together, see [All features together](../guides/order-of-tasks.md#all-features-together) |
| `specknit claim take`, `specknit claim list`, `specknit claim release`, `specknit claim takeover` | *Since 0.8.0.* Claim tasks, so that nobody else starts them, see [Claims of tasks](../guides/claims.md). The only command that uses the network |
| `specknit claim check [CLAIM...] [--base main] [--commits]` | *Since 0.8.0.* Compare a change with the claims of who made it, see [Check a change](../guides/claims.md#check-a-change) |
| `specknit claim renew CLAIM`, `specknit claim widen CLAIM --path FILE --reason TEXT` | *Since 0.8.0.* Accept what [changed on the main branch](../guides/claims.md#when-the-main-branch-changes), or add a file that the task does not name |
| `specknit claim finish CLAIM...`, `specknit claim finish --without-claim REASON` `[--merged [--from COMMIT]]` | *Since 0.9.0.* Judge the commit of `HEAD`, and move the main branch to it together with the verdict, see [Integrate claimed work](../guides/integration.md) |
| `specknit claim submit CLAIM...`, `specknit claim withdraw CLAIM... [--reason TEXT]` | *Since 0.9.0.* [Hand work over](../guides/integration.md#hand-work-over-to-a-verifier) to a verifier, or take it back |
| `specknit claim doctor`, `specknit claim audit [--since COMMIT]` | *Since 0.9.0.* Try [which level the remote has](../guides/integration.md#set-up-the-remote), and find [what got past it](../guides/integration.md#find-what-went-around-it) |
| `specknit claim hook NAME [STATE] [--branch NAME] [--project DIR]` | *Since 0.9.0.* For the [hooks of a bare repository](../guides/integration.md#bare-git-with-access-to-the-server) |
| `specknit auto start`, `specknit auto status`, `specknit auto resume` and others `[--feature X]` | Keep the record of an implementation loop, see [Implementation loop](../guides/implementation-loop.md) |
| `specknit context [--feature X] [--task T012 ...]` | Collect what an agent needs for its tasks, see [Several agents](../guides/brief.md#several-agents) |
| `specknit context --brief` with `--feature X`, `--requirement ID` or `--base REVISION` | Export what a change is about, what it can affect and what is not verified, see [A fresh session](../guides/brief.md) |
| `specknit hook pre-tool-use` | *Since 0.9.0.* What Claude Code runs after `specknit init --hooks`, see [Requirements before an edit](../guides/edit-hook.md) |
| `specknit stack`, `specknit stack setup` | Show the technologies of the project with the current state of their evidence, see [Stack and decisions](../guides/stack-and-decisions.md) |
| `specknit adr new <title>`, `specknit adr list [--status accepted]`, `specknit adr show 0001` | Create and look up decision records, see [Stack and decisions](../guides/stack-and-decisions.md) |

## Migration

From an existing application to a new one, see [the guide](../guides/rewrite.md).

| Command | Purpose |
|---|---|
| `specknit extract`, `specknit extract setup` | Show where the requirements of a studied application come from and which are approved, see [From an existing application to a new one](../guides/rewrite.md) |
| `specknit baseline create NAME`, `specknit baseline diff NAME` | Freeze reviewed requirements, and show what became of each one, see [Baseline](../guides/rewrite.md#baseline) |
| `specknit export --spec-only` with `--out DIR` or `--preview`, `specknit export check [DIR]` | Hand over a specification without its history, or check one, see [Export](../guides/rewrite.md#export) |
| `specknit parity NAME` | Compare two running systems by their test results, see [Parity](../guides/rewrite.md#parity) |

## Options of several commands

- `--json` prints the report for programs. All commands except `init` have it.
- `--profile ci` selects the CI profile, see [Configuration](configuration.md). The default is `local`, also in CI.
- `lint`, `trace`, `verify`, `gate` and `untraced` take `--github-actions` and `--html-report FILE`, see
  [Reports](../integrations/reports.md).
- `verify` and `gate` take `--trusted-base` like `check`, see [Approvals](../security/approvals.md).

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Clean |
| `1` | Defects found |
| `2` | Could not run |

These are the codes of flashtrace. If the output cannot be written, a clean result becomes `2` as well. The exception is the text of
`specknit trace` for the whole project: flashtrace prints it and ignores the failure. `--json` does not.

`review`, `impact`, `matrix`, `tests` and, without `--strict`, `untraced` are for information. They exit with `0` whatever they find. `review check` does not belong to them.

## The active feature

Commands with `--feature` take the ID group, the name of the directory or its path. Without the option, they are about the active
feature. `.specify/feature.json` holds it, and the variable `SPECIFY_FEATURE_DIRECTORY` overrides it, as in Spec Kit. Sessions that
work side by side pass `--feature`, which does not change the active one.

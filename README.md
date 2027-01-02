# specknit

[![npm](https://img.shields.io/npm/v/specknit)](https://www.npmjs.com/package/specknit)
[![Release](https://img.shields.io/github/v/release/Mkots/specknit)](https://github.com/Mkots/specknit/releases/latest)
[![CI](https://github.com/Mkots/specknit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Mkots/specknit/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/Mkots/specknit)](LICENSE)
[![Stars](https://img.shields.io/github/stars/Mkots/specknit)](https://github.com/Mkots/specknit/stargazers)

**Verify what your AI agents actually built.**

Trace requirements to implementation, validate test evidence, detect outdated work and enforce quality policies in CI.

*Requirements verification for AI-assisted development.* One executable, with skills for Claude Code. The checks
[work without them](docs/guides/without-the-skills.md), for requirements that you write by hand or with another tool.

```sh
npm install -g specknit
```

**[See the example →](examples/turborepo)** · [Quick start](#quick-start) · [Website](https://mkots.github.io/specknit/) ·
[Documentation](docs/README.md)

https://github.com/user-attachments/assets/3d372ec1-6082-45c2-b280-f325c7905685

You change what a requirement means and raise its revision from `#1` to `#2`. `specknit trace` names what was made for the
old one:

```text
✘ impl:greeting/fr-001#1  apps/web/src/index.ts:5
    • unwanted: no item needs impl:greeting/fr-001#1

✘ req:greeting/fr-001#2 "FR-001: Greet by name"  specs/001-greeting/spec.md:7
    • uncovered: needs impl:greeting/fr-001#2, which does not exist (revision mismatch: existing revision(s) of impl:greeting/fr-001: 1)

not ok
```

*Real output for the [example project](examples/turborepo), abridged: the full one also lists the two stale tests.*

## Why specknit

**The problem.** Coding agents write code quickly, but the requirements and the code drift apart. After a change it is hard to
know what is still correct, and an agent that you ask twice may give you two answers.

**The solution.** Each requirement has an ID with a revision, and the code and tests made for it carry the same one.
Two commands compare them, without a model and with the same answer every time, for you and for CI:

- `specknit trace` finds requirements without code or tests, and code and tests without a current requirement.
- `specknit gate` adds the results of your tests, and gives [one verdict](docs/verification/gate.md). A pass means that your
  policy is satisfied. It does not prove that the tests are good, and shows [what is known](docs/verification/gate.md#what-a-pass-proves).

Change a requirement and immediately see which code and tests are now stale. With
[policies](docs/verification/policies.md), you say how much each requirement needs.

The IDs are those of [flashtrace](https://flashtrace.github.io/), and an unmodified `flashtrace` can check the result.

## Quick start

Five minutes to your first `trace`, in a Git repository of yours:

```sh
npm install -g specknit   # or: pnpm add -g specknit
cd your-repo
specknit init --minimal
claude
```

Then, in Claude Code: `/specknit-specify <what you want to build>` → `/specknit-plan` → `/specknit-tasks` →
`/specknit-implement`

Finally, see whether every requirement has its code and its tests:

```sh
specknit trace
```

`--minimal` installs only what these steps need, and you can [take more later](docs/getting-started/modes.md).

How long the skills take depends on your feature. To see a finished project first, take [the example](#example). For all
steps, see [the whole workflow](docs/getting-started/workflow.md).

There is little to lose:

- **One command installs it** on Linux and macOS, or take [an executable that needs no Node.js](docs/getting-started/installation.md#without-nodejs).
- **Your project stays a normal Git repository.** `specknit init` adds text files in `.specify/` and `.claude/`, and
  overwrites none of yours.
- **You can remove it at any time.** The links in your code are comments, and your project runs without specknit.
- **You can try it next to Spec Kit**, best on a branch. The skills have names of their own, but both tools keep their
  documents in `.specify/`.

## Example

[`examples/turborepo`](examples/turborepo) is a finished project to clone and look at: a pnpm workspace with two features,
where one relies on the other, Vitest and Playwright tests, and a CI workflow. With specknit installed, you can explore its
requirements without installing anything else:

```sh
git clone https://github.com/Mkots/specknit && cd specknit/examples/turborepo
specknit trace                                  # ends with "ok"
specknit query greeting/fr-001 --downstream     # a requirement, its code and tests, and what relies on it
specknit impact --requirement greeting/fr-001   # what a change of it can affect
```

Now change `req:greeting/fr-001#1` to `#2` in `specs/001-greeting/spec.md` and run `specknit trace` again. You get the output
from the top of this page. `git restore specs` undoes it.

## specknit or Spec Kit

specknit keeps the workflow of Spec Kit: constitution, specify, clarify, plan, tasks, analyze, implement, converge.

- **Take [Spec Kit](https://github.com/github/spec-kit)** if you need skills for another agent than Claude Code, or extensions and
  presets. It has many of them, and a community.
- **Take specknit** if you work with Claude Code, and want one executable without Python and a strict trace by revisions.

| | specknit | Spec Kit |
|---|---|---|
| Runs on | One executable | Python 3.11 or newer, and uv |
| Coding agents | Skills for Claude Code only. The checks need no agent | Many |
| Requirement IDs | With a revision, in the documents, the code and the tests | In the specification and other documents |
| Finding stale code | A command compares revisions, also in CI | The agent compares the code with the documents |
| Extensions and presets | None | Yes |

Checked on 25 December 2026. specknit is before 1.0, see [Versions](CONTRIBUTING.md#versions).

## Install

```sh
npm install -g specknit   # or: pnpm add -g specknit
```

This is for Linux and macOS. [Installation](docs/getting-started/installation.md) has the platforms, and how to pin a version.

### Without Node.js

Take an executable from the [releases](https://github.com/Mkots/specknit/releases), see
[how to check and install it](docs/getting-started/installation.md#without-nodejs).

## Commands

The skills call these commands for you, and you can call them yourself. Core works without the skills. All options are in
[the reference](docs/reference/commands.md).

**Core**: check requirements, code and tests

| Command | Purpose |
|---|---|
| `specknit status` | *Since 0.4.0.* Show where the project stands, its problems and the next steps |
| `specknit explain` | *Since 0.4.0.* Show everything about one requirement, with the reasons for its state |
| `specknit init` | Scaffold .specify/ and the agent skills |
| `specknit check` | Report required tools and project health |
| `specknit lint` | Catch what flashtrace skips silently, and broken records |
| `specknit trace` | Run flashtrace over the whole project |
| `specknit verify` | Check that the tagged tests passed in the last test run |
| `specknit fingerprint` | *Since 0.4.0.* Write down which files a test run is about to test |
| `specknit coverage-files` | *Since 0.10.0.* List the files that the coverage of each Rust test is needed for |
| `specknit gate` | Decide whether the requirements hold, in one verdict from links, test results, scenarios, edge cases and reviews |
| `specknit policy` | *Since 0.4.0.* Show how a change weakens or strengthens what is checked |
| `specknit review` | Show which requirements changed since a Git revision, and what is linked to them |
| `specknit revision` | *Since 0.4.0.* Find texts that changed without a new revision, and raise or confirm them |
| `specknit impact` | Show what a change of a requirement or a file can affect |
| `specknit tests` | Plan a focused test run for the changes since a Git revision, and show what is left to check |
| `specknit replay` | *Since 0.10.0.* Say which old tests to run on the new code, and what their results mean |
| `specknit query` | Look up requirements by ID, feature or file, with their code, tests and links to other requirements |
| `specknit matrix` | Show one row for each requirement, with its design, code, tests and their results |
| `specknit untraced` | List source and test files that lead to no requirement |
| `specknit adoption` | *Since 0.4.0.* Start in a project whose code is older than its requirements |
| `specknit scenarios` | Show the outcomes in a feature's scenarios.md with their evidence |
| `specknit edges` | Show which edge cases of a feature are covered, missing or undecided |
| `specknit approve` | Sign files that specknit.toml protects, after you reviewed them |
| `specknit reporter` | *Since 0.4.0.* Check a reporter for another test runner, and what it writes |

**Delivery**: specify, plan and build with an agent

| Command | Purpose |
|---|---|
| `specknit feature` | Create a feature or show the active one |
| `specknit plan` | Work with a feature's plan.md |
| `specknit tasks` | Create a feature's tasks.md, or show the order of its tasks |
| `specknit claim` | *Since 0.8.0.* Claim tasks for yourself, so that nobody else starts them |
| `specknit auto` | Keep the record of an implementation loop, for the skill /specknit-auto |
| `specknit context` | Collect what an agent needs to work on tasks of a feature, or with --brief to start on a change |
| `specknit hook` | *Since 0.9.0.* Tell Claude Code which requirements a file has when it reads or edits the file |
| `specknit stack` | Show the technologies in .specify/memory/stack.md with the current state of their evidence |
| `specknit adr` | Create and look up records of architecture decisions |

**Migration**: from an existing application to a new one

| Command | Purpose |
|---|---|
| `specknit extract` | Show where the requirements of a studied application come from, what is approved, and what was looked at |
| `specknit baseline` | Freeze reviewed requirements, and show later what became of them |
| `specknit export` | Hand over a specification without its history, or check one |
| `specknit parity` | Compare two running systems by the results of tests that ran against both |

## Documentation

Read it [on the website](https://mkots.github.io/specknit/docs/), which has a search, or [in this repository](docs/README.md).

| About | Pages |
|---|---|
| Start | <a id="the-whole-workflow"></a>[Workflow in Claude Code](docs/getting-started/workflow.md), [Modes](docs/getting-started/modes.md), <a id="upgrades"></a>[Upgrading](docs/getting-started/upgrading.md) |
| Concepts | <a id="how-requirements-are-written"></a>[Requirements and tags](docs/concepts/requirements.md), <a id="dependencies-between-features"></a>[Dependencies between features](docs/concepts/dependencies.md), <a id="what-specknit-is-responsible-for"></a>[What specknit is responsible for](docs/concepts/responsibility.md) |
| Specify and build | <a id="edge-cases"></a>[Edge cases](docs/guides/edge-cases.md), <a id="stack-and-decisions"></a>[Stack and decisions](docs/guides/stack-and-decisions.md), <a id="a-fresh-session"></a>[A fresh session](docs/guides/brief.md), <a id="several-agents"></a>[Several agents](docs/guides/brief.md#several-agents), [Requirements before an edit](docs/guides/edit-hook.md), <a id="order-of-tasks"></a>[Order of tasks](docs/guides/order-of-tasks.md), [Claims of tasks](docs/guides/claims.md), [Integrate claimed work](docs/guides/integration.md), [Review by somebody else](docs/guides/review-of-a-change.md), <a id="implementation-loop"></a>[Implementation loop](docs/guides/implementation-loop.md) |
| Change | <a id="before-and-after-a-change"></a>[Before and after a change](docs/guides/changes.md), <a id="review-a-change"></a>[Review a change](docs/guides/changes.md#review-a-change), [Changed texts](docs/guides/revisions.md), <a id="files-without-a-requirement"></a>[Files without a requirement](docs/guides/files-without-a-requirement.md) |
| Test results | <a id="test-results"></a>[Test results](docs/verification/test-results.md), <a id="several-reports"></a>[Several reports](docs/verification/test-results.md#several-reports), <a id="rust"></a>[Rust](docs/verification/rust.md), <a id="execution-evidence"></a>[Execution evidence](docs/verification/rust.md#execution-evidence), <a id="vitest-and-playwright"></a>[Vitest and Playwright](docs/verification/vitest-and-playwright.md), [Tagging them](docs/guides/tagging-vitest-and-playwright.md), [Other test runners](docs/guides/writing-a-reporter.md), <a id="focused-test-runs"></a>[Focused test runs](docs/verification/focused-test-runs.md) |
| Verdict | <a id="one-gate"></a>[One gate](docs/verification/gate.md), <a id="only-what-a-change-affects"></a>[Only what a change affects](docs/verification/gate.md#only-what-a-change-affects), [Policies](docs/verification/policies.md), [Project status](docs/verification/status.md), <a id="matrix"></a>[Matrix](docs/verification/matrix.md), <a id="scenarios"></a>[Scenarios](docs/verification/scenarios.md), <a id="reviews-of-scenarios"></a>[Reviews of scenarios](docs/verification/scenarios.md#reviews-of-scenarios), <a id="what-a-test-relies-on"></a>[What a test relies on](docs/verification/scenarios.md#what-a-test-relies-on), [Joint changes](docs/verification/joint-changes.md), [Old tests on new code](docs/verification/old-tests.md), <a id="review-of-assertions"></a>[Review of assertions](docs/verification/review-of-assertions.md) |
| Team and CI | [CI](docs/integrations/ci.md), <a id="reports"></a>[Reports](docs/integrations/reports.md), <a id="code-owners"></a>[Code owners](docs/integrations/reports.md#code-owners), <a id="monorepos"></a>[Monorepos](docs/integrations/monorepos.md), <a id="approvals"></a>[Approvals](docs/security/approvals.md), [Weaker checks](docs/security/weaker-checks.md), <a id="configuration"></a>[Configuration](docs/reference/configuration.md) |
| Existing application | <a id="from-an-existing-application-to-a-new-one"></a>[Build it again](docs/guides/rewrite.md), <a id="baseline"></a>[Baseline](docs/guides/rewrite.md#baseline), <a id="export"></a>[Export](docs/guides/rewrite.md#export), <a id="parity"></a>[Parity](docs/guides/rewrite.md#parity) |

## Developing specknit

specknit is specified with itself: the requirements are in `specs/`, the principles in
`.specify/memory/constitution.md`. CI runs `specknit lint`, `specknit trace`, `specknit verify` and the official
`flashtrace` on this repository, so a change of behaviour starts in the spec. `specknit verify` needs the tests to run
with `cargo nextest run`; `cargo test` works too, but leaves no results.

[CONTRIBUTING.md](CONTRIBUTING.md) has the commands that match CI, the rules for `main` and the steps of a release.
Report vulnerabilities privately, see [SECURITY.md](SECURITY.md). `.ignore` hides test fixtures and examples from
the trace.

## License

MIT. Templates and skills are adapted from Spec Kit (MIT, Copyright GitHub, Inc.); see `LICENSE-spec-kit` next to them.
flashtrace, MiniJinja and similar are linked as libraries under Apache-2.0.

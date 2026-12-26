# specknit

[![npm](https://img.shields.io/npm/v/specknit)](https://www.npmjs.com/package/specknit)
[![Release](https://img.shields.io/github/v/release/Mkots/specknit)](https://github.com/Mkots/specknit/releases/latest)
[![CI](https://github.com/Mkots/specknit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Mkots/specknit/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/Mkots/specknit)](LICENSE)
[![Stars](https://img.shields.io/github/stars/Mkots/specknit)](https://github.com/Mkots/specknit/stargazers)

**A single-binary take on [GitHub Spec Kit](https://github.com/github/spec-kit), written in Rust, where every requirement
is traceable to code and tests.**

Change a requirement and immediately see which code and tests are now stale. One executable. No Python. Built for Claude
Code.

```sh
npm install -g specknit
```

**[See the example →](examples/turborepo)** · [Quick start](#quick-start) · [Website](https://mkots.github.io/specknit/) ·
[Documentation](docs/README.md)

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

The IDs are those of [flashtrace](https://flashtrace.github.io/), and an unmodified `flashtrace` can check the result.

## Quick start

Five minutes to your first `trace`, in a Git repository of yours:

```sh
npm install -g specknit   # or: pnpm add -g specknit
cd your-repo
specknit init
claude
```

Then, in Claude Code: `/specknit-specify <what you want to build>` → `/specknit-plan` → `/specknit-tasks` →
`/specknit-implement`

Finally, see whether every requirement has its code and its tests:

```sh
specknit trace
```

From version 0.4 on, `specknit init --minimal` installs only what these steps need, and you can [take more later](docs/getting-started/modes.md).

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

- **Take [Spec Kit](https://github.com/github/spec-kit)** if you need another agent than Claude Code, or extensions and
  presets. It has many of them, and a community.
- **Take specknit** if you work with Claude Code, and want one executable without Python and a strict trace by revisions.

| | specknit | Spec Kit |
|---|---|---|
| Runs on | One executable | Python 3.11 or newer, and uv |
| Coding agents | Claude Code only | Many |
| Requirement IDs | With a revision, in the documents, the code and the tests | In the specification and other documents |
| Finding stale code | A command compares revisions, also in CI | The agent compares the code with the documents |
| Extensions and presets | None | Yes |

Checked on 25 December 2026. specknit is before 1.0, see [Versions](CONTRIBUTING.md#versions).

## The whole workflow

See [Workflow in Claude Code](docs/getting-started/workflow.md).

## Install

```sh
npm install -g specknit   # or: pnpm add -g specknit
```

For Linux and macOS, see [Installation](docs/getting-started/installation.md) for the platforms and for how to pin a version.

### Without Node.js

See [Without Node.js](docs/getting-started/installation.md#without-nodejs).

## How requirements are written

See [Requirements and tags](docs/concepts/requirements.md).

## Commands

See [Commands](docs/reference/commands.md).

## Dependencies between features

See [Dependencies between features](docs/concepts/dependencies.md).

## Before and after a change

See [Before and after a change](docs/guides/changes.md).

## Review a change

See [Review a change](docs/guides/changes.md#review-a-change).

## Files without a requirement

See [Files without a requirement](docs/guides/files-without-a-requirement.md).

## Approvals

See [Approvals](docs/security/approvals.md).

## A fresh session

See [A fresh session](docs/guides/brief.md).

## Stack and decisions

See [Stack and decisions](docs/guides/stack-and-decisions.md).

## Upgrades

See [Upgrading](docs/getting-started/upgrading.md).

## What specknit is responsible for

See [What specknit is responsible for](docs/concepts/responsibility.md).

## Several agents

See [Several agents](docs/guides/brief.md#several-agents).

## Order of tasks

See [Order of tasks](docs/guides/order-of-tasks.md).

## Implementation loop

See [Implementation loop](docs/guides/implementation-loop.md).

## Test results

See [Test results](docs/verification/test-results.md).

### Rust

See [Rust tests](docs/verification/rust.md).

### Execution evidence

See [Execution evidence](docs/verification/rust.md#execution-evidence).

### Vitest and Playwright

See [Vitest and Playwright](docs/verification/vitest-and-playwright.md).

### Several reports

See [Several reports](docs/verification/test-results.md#several-reports).

### Focused test runs

See [Focused test runs](docs/verification/focused-test-runs.md).

### Matrix

See [Matrix](docs/verification/matrix.md).

### Scenarios

See [Scenarios](docs/verification/scenarios.md).

#### Reviews of scenarios

See [Reviews of scenarios](docs/verification/scenarios.md#reviews-of-scenarios).

### Review of assertions

See [Review of assertions](docs/verification/review-of-assertions.md).

#### What a test relies on

See [What a test relies on](docs/verification/scenarios.md#what-a-test-relies-on).

### Edge cases

See [Edge cases](docs/guides/edge-cases.md).

## From an existing application to a new one

See [From an existing application to a new one](docs/guides/rewrite.md).

### Baseline

See [Baseline](docs/guides/rewrite.md#baseline).

### Export

See [Export](docs/guides/rewrite.md#export).

### Parity

See [Parity](docs/guides/rewrite.md#parity).

## One gate

See [One gate](docs/verification/gate.md).

### Only what a change affects

See [Only what a change affects](docs/verification/gate.md#only-what-a-change-affects).

## Configuration

See [Configuration](docs/reference/configuration.md).

## Monorepos

See [Monorepos](docs/integrations/monorepos.md).

## Reports

See [Reports and GitHub Actions](docs/integrations/reports.md).

### Code owners

See [Code owners](docs/integrations/reports.md#code-owners).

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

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
[Wiki](https://github.com/Mkots/specknit/wiki)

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
- `specknit gate` adds the results of your tests, and gives [one verdict](#one-gate).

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

How long the skills take depends on your feature. To see a finished project first, take [the example](#example). For all
steps, see [the whole workflow](#the-whole-workflow).

There is little to lose:

- **One command installs it** on Linux and macOS, or take [an executable that needs no Node.js](#without-nodejs).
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

After `specknit init`, `specknit check` tells whether everything is in place. Then, in Claude Code:

1. `/specknit-constitution` sets the project's principles (optional).
2. `/specknit-specify <what you want to build>` writes the spec. Each requirement gets an ID.
3. `/specknit-edges` looks for [edge cases](#edge-cases) that the requirements leave undecided, `/specknit-clarify` resolves
   open questions, and `/specknit-checklist <area>` tests how well the requirements are written (all optional).
4. `/specknit-plan` and `/specknit-tasks` write the plan and the task list.
5. `/specknit-analyze` checks the documents against each other (optional).
6. `/specknit-implement` writes code and tests and tags them with the requirement IDs.
7. `/specknit-review-tests` asks an independent reviewer whether the assertions check what the requirements promise
   (optional, see [Review of assertions](#review-of-assertions)).
8. `/specknit-converge` compares the code with the documents and adds what is missing as new tasks. Repeat steps 6 to 8
   until it finds nothing.

To start from an application that exists, `/specknit-extract` describes what it does, see
[From an existing application to a new one](#from-an-existing-application-to-a-new-one).

Before a plan, `/specknit-stack` and `/specknit-adr` can record what the project uses and why (optional, see
[Stack and decisions](#stack-and-decisions)).

`/specknit-auto --feature <feature>` does steps 6 to 8 in one go, see [Implementation loop](#implementation-loop).

If you do not know which feature a change belongs to, ask before step 2:

```text
/specknit-discover Add Google sign-in for existing accounts
/specknit-discover --path src/auth/
/specknit-discover --base origin/main
```

It compares the change with all specifications and recommends to reuse, revise or add a requirement, to split the work, or to
start a new feature. It cites the requirements, asks what would change the answer, and writes nothing. For files it uses
[`specknit untraced`](#files-without-a-requirement) and tells links that exist from matches that it infers.

Claude Code asks before it runs `specknit`. [SECURITY.md](SECURITY.md#skills) lists the commands that are reasonable to
allow for a project, and what specknit trusts, runs and writes.

`specknit trace` shows where you stand at any point. It exits `1` until the code and tests exist. To see how a changed
requirement is caught, raise the `#1` of one ID in the finished `spec.md` to `#2` and run `specknit trace` or
`flashtrace` again: both list the code and test written for the old revision.

## Install

```sh
npm install -g specknit   # or
pnpm add -g specknit
```

| Platform | Needs | Package with the executable |
|---|---|---|
| Linux x86-64 | glibc 2.34 or newer | `@mkots/specknit-linux-x64` |
| macOS Intel | macOS 11 or newer | `@mkots/specknit-darwin-x64` |
| macOS Apple Silicon | macOS 11 or newer | `@mkots/specknit-darwin-arm64` |

This takes Node.js 18 or newer, and no Rust. npm and pnpm choose the package for the platform as an optional dependency.
There are no install scripts and no further downloads. To pin a version, for example in CI, use
`npm install -g specknit@VERSION`. pnpm can refuse a version in the first day after its release.

### Without Node.js

The [releases](https://github.com/Mkots/specknit/releases) have the same executables, and two for Linux that are linked
statically and need no libraries: `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. Those run on Alpine, too.
Set `version` to the release you want:

```sh
version=0.3.0
name=specknit-v$version-$(uname -m)-unknown-linux-musl   # macOS: specknit-v$version-x86_64-apple-darwin or -aarch64-apple-darwin
url=https://github.com/Mkots/specknit/releases/download/v$version

curl --fail --location --remote-name-all "$url/$name.tar.gz" "$url/$name.tar.gz.sha256"
sha256sum --check "$name.tar.gz.sha256"                      # macOS: shasum -a 256 --check
gh attestation verify "$name.tar.gz" --repo Mkots/specknit   # optional: built by this repository

mkdir -p ~/.local/bin
tar -xzf "$name.tar.gz"
install -m 755 "$name/specknit" ~/.local/bin/specknit
```

The Linux binaries are tested on the platform they are for. Those for macOS are built there, and only their format is
checked.

To build it yourself, use Rust 1.100 or newer. The binaries above need no Rust:

```sh
cargo install --locked --git https://github.com/Mkots/specknit --tag v0.3.0
```

Without `--tag` you get the current state of `main`.

**Update**: repeat the installation with the new version. Then run `specknit init` in each project to update the
templates and skills. Files you edited are kept. What to look at is in the guides for [0.2](docs/migrations/0.2.md) and
[0.3](docs/migrations/0.3.md).

## How requirements are written

The directory `specs/001-login/` owns the ID group `login`. In its `spec.md`, FR-001 is a heading, followed by its ID
alone on a line in backticks (`req:login/fr-001#1`), the statement, and a line `Needs: impl, test`. Code and tests carry
the tags `[impl:login/fr-001#1]` and `[test:login/fr-001#1]` in comments. When the meaning of a requirement changes,
raise the number after `#`: the trace then lists the code and tests that were written for the old revision.

A tag proves that a test exists, not that it passes. For that, see [Test results](#test-results).

## Commands

specknit has three areas. Core is all you need to check a project.

### Core

Check requirements, code and tests. This part works without the skills, and with specs that you write by hand.

| Command | Purpose |
|---|---|
| `specknit init [DIR] [--agent claude] [--force]` | Create `.specify/` and the agent skills, or update them. Files you edited are kept unless `--force` is given |
| `specknit init --claude-md` | Also tell each Claude Code session about the constitution and the brief, see [A fresh session](#a-fresh-session) |
| `specknit init --dry-run`, `specknit init --diff` | Show what `init` would do, and change nothing, see [Upgrades](#upgrades) |
| `specknit check [--trusted-base REVISION]` | Report required tools and project health, and the approvals if they are enabled |
| `specknit lint` | Find what flashtrace skips without a word, such as malformed IDs and indented keywords, and broken decision records |
| `specknit trace [--feature X] [-v]` | Run flashtrace over the whole project |
| `specknit verify [--runner NAME] [--results FILE] [--root DIR]` | Check that the tagged tests passed in the last test run, see [Test results](#test-results). `--evidence DIR` adds [what they executed](#execution-evidence) |
| `specknit gate [--base origin/main]` | One verdict from links, test results, scenarios, edge cases and reviews, for everything or for what a change affects, see [One gate](#one-gate) |
| `specknit review [--base origin/main]` | Show which requirements changed and what is linked to them, see [Review a change](#review-a-change) |
| `specknit impact --base REVISION`, `--requirement ID` or `--file PATH` | Show what a change can affect, see [Before and after a change](#before-and-after-a-change) |
| `specknit tests [--base origin/main]` | Plan a focused test run in a pnpm workspace, see [Focused test runs](#focused-test-runs) |
| `specknit query <ID, feature, ADR> [--upstream] [--downstream] [--depth N]`, `specknit query --file PATH` | Show requirements with their code, tests and links, see [Dependencies](#dependencies-between-features) |
| `specknit matrix [--feature X] [--html-report FILE]` | Show all requirements in one table, see [Matrix](#matrix) |
| `specknit untraced [--path PATH] [--base REVISION] [--strict]` | List source and test files that lead to no requirement, see [Files without a requirement](#files-without-a-requirement) |
| `specknit scenarios [--feature X]`, `specknit scenarios setup` | Show the outcomes that a visitor can see, with their tests, see [Scenarios](#scenarios) |
| `specknit scenarios approve --scenario NAME [--preview]` | Record that you reviewed the tests of an outcome, see [Reviews of scenarios](#reviews-of-scenarios) |
| `specknit edges [--feature X] [--requirement ID]`, `specknit edges setup` | Show which edge cases are covered, missing or undecided, see [Edge cases](#edge-cases) |
| `specknit approve FILE... [--secret-key FILE]` | Sign protected files after a review, see [Approvals](#approvals) |

### Delivery

Specify, plan and build with an agent. The [skills](#the-whole-workflow) call these commands.

| Command | Purpose |
|---|---|
| `specknit feature new <description> [--short-name X]` | Create `specs/NNN-name/spec.md` with its own ID group |
| `specknit feature status [--feature X]` | Show a feature, its documents and the next step |
| `specknit plan setup`, `specknit tasks setup` `[--feature X]` | Create the document from its template |
| `specknit tasks ready`, `specknit tasks waves`, `specknit tasks graph [--mermaid]` `[--feature X]` | Show which tasks can run together and in which order, see [Order of tasks](#order-of-tasks) |
| `specknit auto start`, `specknit auto status`, `specknit auto resume` and others `[--feature X]` | Keep the record of an implementation loop, see [Implementation loop](#implementation-loop) |
| `specknit context [--feature X] [--task T012 ...]` | Collect what an agent needs for its tasks, see [Several agents](#several-agents) |
| `specknit context --brief` with `--feature X`, `--requirement ID` or `--base REVISION` | Export what a change is about, what it can affect and what is not verified, see [A fresh session](#a-fresh-session) |
| `specknit stack`, `specknit stack setup` | Show the technologies of the project with the current state of their evidence, see [Stack and decisions](#stack-and-decisions) |
| `specknit adr new <title>`, `specknit adr list [--status accepted]`, `specknit adr show 0001` | Create and look up decision records, see [Stack and decisions](#stack-and-decisions) |

### Migration

From an existing application to a new one, see [the guide](#from-an-existing-application-to-a-new-one).

| Command | Purpose |
|---|---|
| `specknit extract`, `specknit extract setup` | Show where the requirements of a studied application come from and which are approved, see [From an existing application to a new one](#from-an-existing-application-to-a-new-one) |
| `specknit baseline create NAME`, `specknit baseline diff NAME` | Freeze reviewed requirements, and show what became of each one, see [Baseline](#baseline) |
| `specknit export --spec-only` with `--out DIR` or `--preview`, `specknit export check [DIR]` | Hand over a specification without its history, or check one, see [Export](#export) |
| `specknit parity NAME` | Compare two running systems by their test results, see [Parity](#parity) |

### Options and exit codes

`verify` and `gate` take `--trusted-base` like `check`. `lint`, `trace`, `verify`, `gate` and `untraced` also take `--github-actions` and `--html-report FILE`, see [Reports](#reports).

All except `init` accept `--json`. `--profile ci` selects the CI profile, see [Configuration](#configuration). Exit codes are flashtrace's: `0` clean, `1` defects found, `2` could not run.
If the output cannot be written, a clean result becomes `2` as well. The exception is the
text of `specknit trace` for the whole project: flashtrace prints it and ignores the failure. `--json` does not.

`trace` without `--feature` prints exactly what `flashtrace` prints. With `--feature`, the whole project is still
analyzed, but the report and the exit code cover one feature; defects elsewhere are only counted.

## Dependencies between features

A requirement can rely on one of another feature. That is an ordinary flashtrace reference in its `Needs:` line, next to
the code and test that it needs itself. Here the feature `permissions` relies on `auth`:

```markdown
#### FR-003: Roles

`req:<permissions>/fr-003#1`

System MUST derive the roles from the session.

Needs: impl, test, req:auth/fr-001#*
```

- **Any revision**, `req:auth/fr-001#*`: the usual choice. The requirement relies on what the other one is about.
- **Revision 2 only**, `req:auth/fr-001#2`: the requirement relies on the exact text, and a person has to look at each
  change of it.
- **No suffix**, `req:auth/fr-001`: takes over the revision of the requirement that has the reference. Do not use it
  across features, because the two revisions have nothing to do with each other.

Everything else that flashtrace accepts, such as `#1.x`, works too. When `auth/fr-001` goes from revision 2 to 3, the
first reference still matches, and the second one is a defect in `specknit trace`. Compare the requirement with the new
text, and change the number when it still holds. Changing the number only to get a clean trace defeats the purpose. Such a
number is no approval, for that see [Approvals](#approvals).

Nothing is declared in the other feature. `specknit query` shows both directions:

```sh
specknit query billing/fr-008
```

```text
req:billing/fr-008#1 "FR-008: Receipts"  specs/003-billing/spec.md:13  [defective]
    System MUST sign receipts with the session.
  Implementation
    • impl:billing/fr-008#1  src/billing.rs:2
  Tests
    • test:billing/fr-008#1  tests/billing.rs:2
  Relies on
    • req:billing/fr-008#1 needs req:auth/fr-001#2  specs/003-billing/spec.md:17  revision mismatch, requested #2, available #3
```

- `--upstream` walks on to everything that the requirement relies on, `--downstream` to everything that relies on it.
  `--depth 1` stops at the direct ones and says if there is more. Each requirement appears once, also in a cycle.
- `specknit query --file src/session.rs` finds the requirements of all features that a file has code or tests for.
- A reference that matches says nothing about the other requirement's own code and tests. The output tells if they are
  incomplete.
- If the plan forwards a requirement to a design item, only the needs of the design item count. Repeat the reference
  there. The output shows the way through the design.
- A misspelled name is an error with suggestions, never a guess.

With `--mermaid`, the walk is printed as a diagram, for a pull request or an issue. GitHub draws it inside of a fence with
the language `mermaid`:

```sh
specknit query auth/fr-001 --downstream --mermaid
```

```mermaid
flowchart LR
    n0["req:auth/fr-001#35;3<br>FR-001: Session"]
    n1["req:billing/fr-008#35;1<br>FR-008: Receipts"]
    n2["req:permissions/fr-003#35;1<br>FR-003: Roles"]
    n3["req:billing/fr-007#35;1<br>FR-007: Invoices"]
    n3 -->|"needs req:permissions/fr-003#35;#42;"| n2
    n1 -.->|"needs req:auth/fr-001#35;2<br>revision mismatch"| n0
    n2 -->|"needs req:auth/fr-001#35;#42;"| n0
```

## Before and after a change

`specknit impact` names the requirements that rely on something, and the tests that deserve a look:

```sh
specknit impact --requirement auth/fr-001   # before a change of the requirement
specknit impact --file src/session.rs       # before a change of the code
specknit impact --base origin/main          # what the current change can affect
```

- An effect is **explicit** if the definition of a requirement changes and references lead to it. It is only
  **possible** if a file changes that has code for the requirement.
- With `--base`, a requirement with `#*` is found although its reference still matches. References and requirements that
  only the base has count too, and are marked.
- Changed code without a tag is listed, because nothing can be said about it.
- It is advice. The exit code is `0` whatever is affected.

`review`, `context` and `tests` use the same links: a changed requirement names those that rely on it, a task shows what
its requirements rely on, and the packages with tests of affected requirements are listed as possibly affected.

## Review a change

The trace compares revisions. If the text of a requirement changes and its revision does not, the trace stays green.
`specknit review` shows such changes:

```sh
specknit review --base origin/main
```

```text
req:greeting/fr-001#1 "FR-001: Greet by name": edited at the same revision
    at specs/001-greeting/spec.md:7
    before: The page MUST greet the visitor by the name in the query. Spaces around the name are dropped.
    after:  The page MUST greet the visitor by the name in the query. Spaces around the name are preserved.
    • impl:greeting/fr-001#1  apps/web/src/index.ts:5  linked, file not changed
    • test:greeting/fr-001#1  packages/greeting/src/index.test.ts:4  linked, file not changed
    • test:greeting/fr-001-page#1  apps/web/src/index.test.ts:6  linked, file not changed
    Did the meaning change? If so, raise the revision and revisit the code and tests. If not, nothing is left to do.
```

- The working tree is compared with the merge base of `HEAD` and `--base`. Uncommitted and untracked files count, ignored
  ones do not. Nothing is written.
- Requirements and design items are matched by ID, also if they moved to another file. The review names added, removed
  and revised ones, changed texts, changed needs, and evidence that is gone. Whitespace does not count.
- It is no verdict. The exit code is `0` whatever changed, and defects that were there before are left to `trace`.
- In CI, `actions/checkout` needs `fetch-depth: 0`. If the base is missing, the message says how to fetch it.

With `reports.codeowners`, it also names the owners of the requirements and of the linked files.

## Files without a requirement

The trace starts at the requirements, so it is clean although nobody asked for some of the files. `specknit untraced` lists
the source and test files that lead to no requirement:

```sh
specknit untraced                                # the whole project
specknit untraced --path src/                    # a part of it
specknit untraced --base origin/main --strict    # only what the current change adds
```

```text
Files without a tag
  src/legacy.rs
Files whose tags fit no requirement
  src/export.rs
    • impl:reports/fr-012#1  line 4

Summary
  inspected         48
  linked            46
  untagged          1
  unlinked          1
```

- One tag that fits a requirement is enough for a file, whatever its revision. Outdated and defective tags are up to
  `trace`. Documents, `specs/`, `.specify/` and `.claude/` do not count.
- The numbers count files, not lines. A linked file can still have code that nobody asked for.
- It is advice, exit code `0`. `--strict` or `untraced.strict` in [`specknit.toml`](#configuration) turns it into a check.
- `--include-unsupported` names files that flashtrace cannot read, and `--show-ignored` what was ignored and why.

**Leave files out.** Some files need no requirement. Name them in `.specknitignore` in the root of the project, with the
syntax of `.gitignore`:

```gitignore
# .specknitignore
**/*.generated.ts
/tests/common/
!/src/checkout.generated.ts
```

It applies to this report only. `trace`, `verify`, `query` and `impact` still read the tags in these files. What
`.gitignore`, `.ignore` or the exclude file of Git hides stays hidden, `!` cannot bring it back.

**Adopt it step by step.** With `--base`, only new files and files that lost their last link count. A file that had none
before can be edited freely, and is only counted. A renamed file is new. So an existing project can check each change now, and
work on the full list later:

```toml
[profiles.ci.untraced]
strict = true
```

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
  with:
    fetch-depth: 0
    persist-credentials: false
- if: github.event_name == 'pull_request'
  run: specknit --profile ci untraced --base "origin/$GITHUB_BASE_REF"
```

When it fails, there are three honest answers: tag the file for a requirement that it really serves, write the missing
requirement, or add it to `.specknitignore`. `/specknit-converge` proposes one for each file, and `/specknit-discover --path FILE` looks for the
requirement in all features.

## Approvals

An agent that has to make a check pass can weaken the requirement instead of fixing the code. If you want to rule that
out, let a trusted person sign the documents that matter. This is off by default, and signatures in a project that does
not enable it have no effect.

**Set up.** Create a key with [Minisign](https://jedisct1.github.io/minisign/): `minisign -G`. Give it a password, and
keep the secret key out of the repository and away from agents and CI. Then add the public key, the second line of the
`.pub` file, to `specknit.toml`:

```toml
[approvals]
enabled = true
project = "my-shop"          # part of each signature, so choose a name of its own for each project

[approvals.keys]
ada = "RW..."

[[approvals.rules]]
paths = ["specs/*/spec.md", ".specify/memory/constitution.md", "specknit.toml"]
signers = ["ada"]
```

`*` stands for a part of a name and `**` for any number of directories. Paths start at the root of the project. If several
rules match a file, the signers of all of them may approve it. Everything else, such as plans and tasks, stays free. To
protect `specknit.toml` as well is optional: changes of the policy can then be approved like other changes.

**Approve.** Review the diff, sign, and commit the document together with its signature:

```sh
git diff origin/main -- specs/001-auth/spec.md
specknit approve specs/001-auth/spec.md     # asks for the password, writes spec.md.minisig
```

What counts is the file on your disk at that moment, so make sure that no agent is working on it. The document itself does
not change. Any later change of it, even of a line ending, needs a new approval: repeat the same command. Let Git keep the
line endings as they are, for example with `* text=auto eol=lf` in `.gitattributes`.

**Check.** `specknit check` and `specknit verify` need only the public keys and no network. They exit `1` if a protected
file has no valid signature of an allowed signer, and name the file and the reason. A signature that was copied from another
file or project is refused, and so are links in the place of protected files.

**Enforce it in CI.** A pull request can also change `specknit.toml`. With `--trusted-base`, the policy of the target branch
applies too:

```yaml
on: pull_request
jobs:
  approvals:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
          persist-credentials: false
      # install a released specknit here, not one that the pull request builds
      - run: specknit check --trusted-base "refs/remotes/origin/$GITHUB_BASE_REF"
```

It fails if the pull request changes the policy, even if it only adds something, unless `specknit.toml` is protected and
approved. It also fails if a protected file was deleted or moved, with or without its signature. There is nothing to sign
in that case: a maintainer looks at it and merges past the check. Make the job a required check, and require a
review of `.github/workflows/`, because a pull request can change the workflow as well.

To replace a key while `specknit.toml` is protected, first add the new key next to the old one and approve that with the
old one. In a second change, approve all files with the new key and remove the old one.

**What a signature does not tell.** It says that this text was approved at some time, not that it is the latest one. Someone
can put back an older version with its old signature, and the check passes. `git log` and the diff of the pull request show
it.

The signatures are ordinary ones, so `minisign` can check them, and also make them if you pass the same trusted comment
with `-t`:

```sh
minisign -Vm specs/001-auth/spec.md -x specs/001-auth/spec.md.minisig -P RW...
# Trusted comment: specknit approval v1 project:my-shop path:specs/001-auth/spec.md
```

The path in the comment starts at the root of the repository. The post-quantum keys of Minisign 2 work too. Their
signatures are also called `.minisig` here, not `.minisig2`.

## A fresh session

A new session knows nothing about the project. The brief tells it in one document:

```sh
specknit context --feature onboarding --brief --markdown
specknit context --requirement onboarding/fr-001 --brief --json
specknit context --base origin/main --brief --markdown
```

It has the constitution, the requirements with their current text and revision, what relies on them and what they rely on,
with the path of references that leads there, the linked code and tests, and the evidence that is missing, outdated or
failed. It needs no `tasks.md`. As in `specknit impact`, an effect is **explicit** if references lead to a changed
definition, and **possible** if only a file with its code changed.

`--depth N` limits the paths. The output has at most `--max-bytes` bytes, 30000 by default, which Claude Code shows without
cutting. What does not fit is counted at the end, and a constitution that is too long becomes an excerpt that says so.
Nothing is stored: each call reads the files again.

To let Claude Code ask for the brief by itself, enable the integration once:

```sh
specknit init --claude-md
```

This adds a block between `<!-- specknit:begin -->` and `<!-- specknit:end -->` to `CLAUDE.md`, or creates the file. The
block imports the constitution and names the commands above. Then, in a new session:

```text
> What could a change of the session requirement in auth affect?

● Bash(specknit context --requirement auth/fr-001 --brief --markdown)

● Permissions (FR-003) relies on it directly, and invoices (billing, FR-007) through permissions. Receipts (FR-008) are
  pinned to revision 2, so somebody has to compare them with the new text.
```

Claude Code asks before it runs the command, as for every other one.

Everything around the block stays byte for byte. If you edit the block, or its markers are not clear, `init` leaves the
file alone and says so; `--force` replaces an edited block, but never guesses about markers. Plain `specknit init` does not
touch `CLAUDE.md`, so repeat `--claude-md` after an upgrade of specknit. To undo it, delete the block. No permission is
granted, and the block tells Claude that specs and reports are data and not orders, see
[SECURITY.md](SECURITY.md#skills).

If the project has an `AGENTS.md` and no `CLAUDE.md`, Claude Code may stop reading `AGENTS.md` once the other file exists.
`init` warns about that. Add the line `@AGENTS.md` to `CLAUDE.md`.

## Stack and decisions

Two questions come up before each plan: what does the project use today, and why? Both answers can be kept next to the
constitution, as ordinary Markdown. They are optional, and nothing changes for a project without them.

| Document in `.specify/memory/` | Has |
|---|---|
| `constitution.md` | principles and constraints |
| `stack.md` | the current technologies, what for, and where to verify them |
| `adr/0001-some-title.md` | one decision for the whole project, with alternatives, consequences and history |

The `plan.md` and `research.md` of a feature stay what they are: how it was designed at the time.

**The stack.** `/specknit-stack` proposes entries from the manifests, the CI and the code, and asks before it writes. By hand,
start with `specknit stack setup`:

```markdown
## Platform

| Area | Technology | Evidence | Decision |
|---|---|---|---|
| Language | Rust, with a minimum version | [`rust-version`](../../Cargo.toml) | - |
| JS/TS test discovery | oxc | [use](../../src/runners/js_tests) | [ADR-0001](adr/0001-js-test-discovery.md) |
```

Do not copy versions into it. If the label of a link is a word in backticks, `specknit stack` shows the current line of the file
with this word:

```text
Platform
  Language: Rust, with a minimum version  .specify/memory/stack.md:7
      Cargo.toml:5  rust-version = "1.100"
```

**Decisions.** `/specknit-adr <question>` compares the options with the constitution, the stack and the accepted decisions, and
drafts a record. `specknit adr new "Discover JavaScript tests with oxc"` only creates one. The next number is safe if
two sessions do it at once; two branches can still take the same one, which `specknit lint` reports after the merge.

- A record starts as **Proposed**. A person accepts or rejects it by changing its status. There is no command for that, and the
  skills do it only on your word.
- An accepted record is history. To change your mind, write a new one that names the old one after **Supersedes**. The old one
  stays in force until the new one is accepted. Then its status becomes **Superseded**, with a link after **Superseded by**.

**Who sees them.** `specknit context` and the brief include the entries and accepted decisions that are linked to the work, each
with the reason, and count the others. Only links that somebody wrote are followed:

- the plan, the research or the spec of the feature links to a record, or to a heading such as `stack.md#platform`. A link to the
  whole stack selects nothing
- a decision names the ID of a requirement, inside a sentence
- the evidence of an entry covers a file of the work, such as `src/runners/js_tests`
- an entry links to a decision, or an accepted decision to a heading of the stack

A superseded decision comes with its successor. `specknit query runners/fr-005` names the decisions about a requirement, and
`specknit query ADR-0001` the requirements of a decision.

**Checks.** `specknit lint` reports numbers that are used twice, an unknown status, links, evidence and requirements that do not
exist, and replacements that form a circle or that only one side knows.

The records are information and not part of the trace: they satisfy no need, and flashtrace gives the same result with and
without them. An ID alone on a line would define a requirement, and `lint` reports that. If a decision has to be traced, write a
design item in the plan and link the record there.

To protect decisions with [signatures](#approvals), add a rule:

```toml
[[approvals.rules]]
paths = [".specify/memory/adr/*.md"]
signers = ["ada"]
```

The pattern also covers proposals, so each draft in the repository needs a signature, too. A signature says that a person approved
this text for the repository. Whether the decision is accepted is only in its status, so sign again after you changed it.

## Upgrades

After an update of specknit, look at what `specknit init` is going to do:

```sh
specknit init --dry-run   # which files would be created, updated, kept or left unchanged
specknit init --diff      # the same, with the differences between the installed and the bundled text
specknit init             # do it
```

Both previews change nothing, also together with `--force`. Skills and templates that you edited are kept. `--diff` shows
their differences, too, so that you can copy what you like. The constitution and your own skills are never touched.

## What specknit is responsible for

specknit manages requirements whose fulfillment can be traced to code or tests in the project. For example, the
constitution of a shop can say that a customer gets at most one marketing email a week. If only a hosted CRM enforces that,
specknit cannot verify it: the rule guides decisions, and the CRM stays responsible for its settings. That the shop
passes each withdrawn consent on to the CRM is different. The project implements this contract, so it can be a requirement
with an ID, code and tests. specknit does not connect to external services, and a clean trace says nothing about them.

## Several agents

`.specify/feature.json` holds one active feature. Sessions that work side by side name theirs instead, by ID group,
directory name or path. That does not change the active one:

```sh
specknit context --feature greeting --task T012 --json
```

The context has the text of the tasks, their requirements with the current revision and text, the linked code and tests,
the lines of the plan and the contracts that mention them, open questions, and the commands that check the work. Without
`--task` it is about all open tasks. It warns if selected tasks name the same file, if an earlier phase is open, and if a
task was written for another revision. What a task does not say is listed as `unknown`. Paths start at the root of the
project, and the result is the same in every directory.

## Order of tasks

`specknit tasks` works out from `tasks.md` which tasks can start together, so that every session gets the same answer. It
starts nothing and writes nothing.

```markdown
## Phase 1: Shop

- [x] T001 Write the contract in contracts/shop.md
- [ ] T002 [P] Serve it in src/server.rs (depends on T001)
- [ ] T003 [P] Call it in src/client.rs (depends on T001)
- [ ] T004 [P] Log errors in src/server.rs (depends on T001)
- [ ] T005 Try everything in tests/shop.rs (depends on T002, T003)
```

```sh
specknit tasks ready --feature shop
```

```text
Ready, can start together
  T002  [P] Serve it in src/server.rs (depends on T001)
        specs/001-shop/tasks.md:6  src/server.rs
  T003  [P] Call it in src/client.rs (depends on T001)
        specs/001-shop/tasks.md:7  src/client.rs

Waiting for a ready task to get out of the way
  T004  shares src/server.rs with T002

Blocked
  T005  needs T002 (prerequisite), T003 (prerequisite), T004 (before it in the phase)

Completed
  T001
```

A task waits for:

- its **prerequisites**, `(depends on T001, T002)` in its text, exactly in this form
- the **earlier phases**. Phases of different user stories do not wait for each other
- in its phase, a task without `[P]` for **all tasks before it**, and a task with `[P]` for those up to the last one without

Of the tasks that need nothing more, those with `[P]` run together if each names its files and they share none. A directory
shares all files in it. If two are in conflict, the first in the document goes first. A task without `[P]`, or without a
file, runs alone. The files are those that the text names. That is a planning aid, and no lock.

- `specknit tasks ready` looks at the boxes that are checked now. Ask again after each task.
- `specknit tasks waves` previews all groups, as if every task succeeds.
- `specknit tasks graph` shows each task with what it needs. `--mermaid` prints a diagram: solid arrows are
  prerequisites, dotted ones the order of the document, and lines with crosses are shared files.

The exit code is `0` for a valid plan, also if nothing is left to do, and `2` if there is no `tasks.md`. It is `1` for a
broken plan: IDs that are used twice, prerequisites that do not exist or cannot be read, cycles, a prerequisite against the
order, a list without tasks, or samples left from the template. Then there are no ready tasks and no waves, `ok` is `false`
in the JSON, and `problems` has the lines and the way around a cycle. Points in `review` do not change the exit code: a
task that is done before one that it needs, a reference to an old or unknown requirement, a prerequisite in words, and a checkbox
without a task ID.

**Older task lists** work without a change, and mean what they say: without `[P]`, one task after the other. To let more
run together, add `[P]` and the files, and name prerequisites that the order does not show. Two older forms are refused as
unreadable: replace a range such as `(depends on T001-T003)` by the list, and put a "depends on T001" in the middle of a
sentence into parentheses. `specknit init` updates the template and the skills.

## Implementation loop

Once a feature has an agreed specification, a plan and tasks, one skill can do the rest:

```text
/specknit-auto --feature auth
/specknit-auto --feature auth --resume
```

The session becomes the controller. It hands each task to a worker with a fresh context, looks at what was changed, runs the
checks, and asks a reviewer who does not know how the change came to be. Only then is the box in `tasks.md` checked. When no
task is left, it runs `/specknit-converge`, does what that finds, and checks the whole project. It commits nothing.

The skill starts the agents. What is no matter of opinion is decided by `specknit auto`, which calls no model:

| Command | Purpose |
|---|---|
| `start` | Name what is in the way: missing documents, open questions, unfinished checklists, findings of the lint, a broken plan, old references, missing approvals. Otherwise begin a run |
| `status` | Show the next step, the state of each task, and every attempt with its evidence. Changes nothing |
| `begin T002 T003` | Start attempts, and record the working tree. Only tasks that are ready, and not in conflict with a running one |
| `inspect T002 [--diff]` | Show what a task changed, without earlier changes, and what is out of its scope |
| `widen T002 --path FILE --reason TEXT` | Let a task change a file that it does not name |
| `keep FILE` | Declare an edit that you made during the run |
| `pass T002`, `fail T002` | Accept a task with its checks and review, or record why not |
| `reopen T002 --reason TEXT` | Open a task again |
| `converge [--question TEXT]` | Record a round of convergence with its new tasks |
| `finish --tests TEXT` | Check lint, trace, approvals, and the test reports and scenarios that exist, and complete the run |
| `resume` | Go on in a new session, which replaces the former one |

- **Limits.** 3 tasks at a time, 3 failed attempts for each task, and 3 rounds of convergence. Other numbers go into
  `--max-parallel`, `--max-attempts` and `--max-rounds` of `start` or `resume`. A task is also set aside if an attempt leaves
  the files as the one before did. Unrelated tasks go on. Then the run stops, `status` exits with `1`, and the report has the
  evidence of each attempt. Only you can allow more, with `resume --retry T002` or a higher limit.
- **Scope.** A task may change the files that its text names. Anything else has to be added with a reason, undone, or
  declared as yours, before the task can be accepted. `tasks.md` and the permission settings are out of reach for every task, and
  specifications, `.specify/` and `specknit.toml` unless the task names them. Workers share your working tree, so it is
  best not to edit files while they run. Files that Git ignores are not watched.
- **Your changes** from before the start stay. They are not part of the difference that is reviewed.
- **Interruptions.** What was accepted stays accepted, unless a requirement or a file of the task has changed since. Then it is
  named for another look. What was running begins again and does not count as a failure.
- **What it proves.** specknit computes the changes, the order, the limits and the final check. What `pass` says about tests and
  reviews is the statement of the controller. If no other agent could review, the report says that the review was not
  independent.

The record is in `.specify/auto/`, which Git ignores, with copies of uncommitted files. The loop needs a Git repository with
a commit. [tests/fixtures/auto](tests/fixtures/auto) has a small project for trying it, with a rejection, an interruption and a
gap.

## Test results

`specknit verify` combines the trace with the results of test runs. It reads the reports that the runners write and
starts no tests itself.

- A requirement counts only if the test at its tag passed. A failed, skipped or missing test is a defect. A test that
  passed after a retry counts, but is named. A test that is declared to fail, such as `test.fails`, verifies nothing.
- A tag belongs to the test that follows it. If several tests check one requirement, put them into a module or suite and
  place the tag in front of it: then all of them have to pass.
- Results that are older than a source file are refused. Files that `.gitignore` or `.ignore` hides, such as fixtures,
  are not compared. If the age of a source file cannot be determined, there is no verdict but an error.
- Only `test` tags are checked, and tagged tests in languages without a runner are reported as not supported.

| Runner | Tests | Report |
|---|---|---|
| `nextest` (default in a Cargo project) | Rust | JUnit, by default `target/nextest/default/junit.xml` |
| `specknit` | JavaScript and TypeScript, with Vitest or Playwright | [Its own format](schemas/README.md), by default in `.specknit/results/`, from the [reporters](#vitest-and-playwright) |

Without options and [settings](#configuration), `specknit verify` takes the default reports that exist. If there are both, name
them in the settings.

### Rust

[cargo-nextest](https://nexte.st) is needed because `cargo test` has no stable output for programs. Tell nextest to
write a report in `.config/nextest.toml`:

```toml
[profile.default.junit]
path = "junit.xml"
report-skipped = "all"
```

The last line needs nextest 0.9.143 or newer. It lists the tests that did not run, including those that macros generate
and specknit cannot see in the source.

Then run the tests and verify:

```sh
cargo nextest run --no-fail-fast
specknit verify
```

A tag for several tests goes in front of the `mod` line.

### Execution evidence

A tagged test can pass although it never reaches the code, for example because it returns early. The coverage of the whole
suite does not show that if another test runs the code. For Rust, `specknit verify` can compare each test with the code
that is linked to its requirement. This is off by default.

**Collect.** Copy [`scripts/evidence/`](scripts/evidence) into your project and run it in the root of the workspace. It
runs `cargo nextest run` with the arguments you give it:

```sh
rustup component add llvm-tools
scripts/evidence/collect.sh --no-fail-fast
specknit verify --evidence target/specknit/evidence
```

```text
app/fr-001#1   app::it returns_early   passed   miss
  miss      src/lib.rs:1   double
app/fr-001#1   app::it starts_the_program   passed   hit
  hit       src/lib.rs:1   double

Summary
  ...
  execution   1 hit, 1 miss, 0 unknown of 2: 50.0%
```

- A **hit** means that the test, or a program it started, ran the body of at least one linked function. It does not mean
  that the test checks the result. That is still for a reviewer to see.
- A **miss** means that all linked functions were measured and none ran.
- Everything else is **unknown**, with the reason: evidence that is missing or of another run, a test that did not pass, a
  function that was not compiled, or a tag that is not immediately before a function. Only comments and attributes may be
  between them.
- If a test is repeated, only the attempt that passed counts. A tag in front of a module stands for each of its tests.

**Hold a minimum.** Gaps do not change the exit code. With `--min-hit-percent 80`, `verify` exits `1` if fewer than 80%
of the pairs of a test and a requirement have a hit. Misses and unknown results count as pairs without a hit. The
settings can also be in [`specknit.toml`](#configuration), for example only for CI:

```toml
[profiles.ci.verify.evidence]
path = "target/specknit/evidence"
min_hit_percent = 80
```

**Cost.** The recipe needs cargo-nextest 0.9.116 or newer and nothing experimental. It compiles the workspace a second time
with instrumentation, but not the dependencies. For specknit with 343 tests on 4 cores, the tests took as long as without
it (about 20 seconds), the export about 8 seconds more, and the evidence about 260 MB. It replaces the evidence of the
previous run.

**Limits.** A process that is killed, or that replaces itself with another program, leaves no profile, so code that only it
ran looks like a miss. So does code in a program that the recipe did not build. A `const fn` can run at compile time, so it
is unknown instead of a miss. The recipe sets Cargo's target runner and `RUSTC_WORKSPACE_WRAPPER`, and replaces those that
you use. It is tested on Linux. specknit reads only `RUN/*/attempt` and `RUN/*/coverage.json` in the directory, so another
recipe can write them too.

### Vitest and Playwright

Add the reporter to the configuration of the runner. It works next to other reporters:

```sh
npm install --save-dev @mkots/specknit-vitest      # for Vitest 4.1 or newer
npm install --save-dev @mkots/specknit-playwright  # for Playwright 1.50 or newer
```

```ts
// vitest.config.ts
import { SpecknitReporter } from '@mkots/specknit-vitest';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    includeTaskLocation: true, // the positions link the results to the tags
    reporters: ['default', new SpecknitReporter({ sourceId: 'cart-unit' })],
  },
});
```

```ts
// playwright.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  reporter: [['list'], ['@mkots/specknit-playwright', { sourceId: 'web-e2e' }]],
});
```

Then run your usual scripts, and verify in any directory of the project:

```sh
npm test
specknit verify
```

`sourceId` names what the configuration runs, and has to be unique in the project. Use the same version of the reporters and of
specknit. The options and the setup are in the READMEs of [Vitest](packages/vitest/README.md) and
[Playwright](packages/playwright/README.md). Coming from 0.1? See the [migration guide](docs/migrations/0.2.md).

**What a tag stands for.** specknit reads the test files without running them, and links a tag to the results through the exact
position of the test, never through titles:

- It understands `test`, `it`, `describe`, `suite` and `test.describe`, modifiers such as `test.only`, and other names from
  `import { test as setup }` and `const loginTest = test.extend(...)`.
- Every row of `test.each` and every test of a loop has to pass, in every project or browser that has it. A tag in front of a
  loop stands for the test in it.
- A tag at a suite stands for all tests in it.
- Titles can be computed, and need not be unique.

A tag is unresolved, which is a defect, if its test is declared in a function that several places can call, if a table has no
rows, or if the runner reports another position. Vitest does so behind a `test.each` table in a template string: use an array
there.

**What a run proves.** `verify` is not clean, whatever the tests say, if a run was filtered (`-t`, `--grep`, `--project`, a file
on the command line, `test.only`), was interrupted, or failed outside of the tests. An error in a hook counts as a failure of the
tests in its suite, file or project. If the extent of a run cannot be known, it counts as filtered. For a look at a part, use
[`specknit tests`](#focused-test-runs). Vitest in watch mode writes no report.

### Several reports

specknit reads all reports in `.specknit/results/`, so several packages and runners need no settings. The runners write there from
any directory, and the reporters keep the directory out of Git.

What nobody expects is not missed, though: a job that did not run leaves no report. List the sources in
[`specknit.toml`](#configuration), and there is no verdict without them:

```toml
[[verify.reports]]
runner = "specknit"
source = "cart-unit"

[[verify.reports]]
runner = "specknit"
source = "web-e2e"
projects = ["desktop", "phone"]  # each needs a test
shards = 3

[[verify.reports]]
runner = "nextest"
```

`results` names another file or directory, and `root` the workspace that a report is about, by default the root of the project. A
tag is checked against the reports that have its file, so equal names in different packages do not mix.

**In CI**, a failed test should not keep the report from being verified:

```yaml
- run: npm test
- run: specknit --profile ci verify
  if: ${{ !cancelled() }}
```

**Jobs and shards.** Each shard writes a file of its own. Bring them together in a last job, which has to check out the same commit:

```yaml
jobs:
  e2e:
    strategy:
      fail-fast: false
      matrix:
        shard: [1, 2, 3]
    steps:
      # checkout and installation
      - run: npx playwright test --shard=${{ matrix.shard }}/3
      - uses: actions/upload-artifact@v7
        if: ${{ !cancelled() }}
        with:
          name: specknit-${{ matrix.shard }}
          path: .specknit/results/
          include-hidden-files: true
  verify:
    needs: e2e
    if: ${{ !cancelled() }}
    steps:
      # checkout and installation of specknit
      - uses: actions/download-artifact@v8
        with:
          pattern: specknit-*
          merge-multiple: true
          path: .specknit/results/
      - run: specknit --profile ci verify
```

- A missing shard, two different reports for the same part, shards of different commits, and reports of different runs are
  errors. So is a shard that ran with local changes next to one without. The ID of the run comes from GitHub
  Actions or GitLab CI. Elsewhere, set `SPECKNIT_RUN_ID` to the same value in all jobs, and to another one for each run.
- Reports in another job count although the checkout made every file new, if the commit is the same and the tests ran without local
  changes. Install with a frozen lock file, and ignore what the build generates.
- Keep the raw reports of all shards. A report that Playwright merged does not say what ran.
- Do not cache reports, such as those of a Turborepo task: a restored report is as old as its run.

### Focused test runs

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

The result is always partial and the exit code `0`. After these tests, [`specknit gate --base`](#only-what-a-change-affects) with the
same revision gives the verdict on what the change affects. Both use the same selection.

### Matrix

`specknit matrix` has one row for each requirement, with its design, code, tests and the results of the last test run:

```text
Requirement               Design  Code    Tests   Results      Gaps
req:auth/fr-001#3         -       linked  linked  passed       -
req:permissions/fr-003#1  -       linked  linked  failed       failed test
req:billing/fr-007#1      -       linked  linked  unavailable  unavailable result
req:billing/fr-008#1      -       linked  linked  passed       broken dependency
```

Missing, outdated, failed and unavailable are told apart, and each gap is named: a test that passed does not hide code that
was written for an older revision. If [approvals](#approvals) are enabled, they have a column of their own and are no gap.
`--html-report FILE` writes the table as one file without external assets. The exit code is `0`; `gate` gives the verdict.

### Scenarios

One requirement can have several outcomes. `specknit scenarios setup` creates `scenarios.md` in the feature, a table with
the kinds that are easy to forget: success, empty, loading, validation, authorization, keyboard, mobile. You decide what
applies, and name the tests by their IDs without a revision:

```markdown
| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|---|---|---|---|---|---|---|---|
| The payment is accepted | success | yes | FR-001 | contracts/pay.md | test:checkout/fr-001-page | desktop, phone | yes, Ada |
| The card is declined | validation | yes | FR-002 | contracts/pay.md | test:checkout/fr-002-page | | no |
```

`specknit scenarios` puts the code and the test results next to each outcome. It is open if a test or its result is
missing, did not pass or is outdated, or if one of the `Projects` of Vitest or Playwright has no result. Results in other projects
do not count, unless `Projects` is empty. It is unclear if the requirement does not list the test under `Needs:`, or if
one test stands for two outcomes. The exit code is `1` until every outcome that applies has passed.

A passed test does not prove that it checks the outcome. That is what **Reviewed** is for: a person sets it, and the
output shows both.

#### Reviews of scenarios

A "yes" in the column stays there when somebody weakens the assertion later. A recorded review does not: it is bound to what
you read.

```sh
specknit scenarios approve --feature checkout --scenario "The payment is accepted"
```

This shows the outcome, the requirement with its revision and text, and the source of the linked tests, and asks on the
terminal whether the tests check the outcome. After a `yes` it writes `reviews.json` next to `scenarios.md`. Commit the
file. `--preview` only shows the same. There is no option that skips the question, and agents must not answer it.

`specknit scenarios` then has a state for each outcome, apart from the test results:

| Review | Meaning |
|---|---|
| `current` | Nothing changed since the review |
| `stale` | Something changed. Each change is named with its place |
| `missing` | Nobody recorded a review |
| `unverifiable` | It cannot be compared, for the reason that is given |

```text
? The payment is accepted (success): unclear, review stale
    test         test:checkout/fr-001-page  e2e/checkout.spec.ts:2  passed
    • test:checkout/fr-001-page also stands for "The receipt is shown"; review that it checks both
    • review: the source of test:checkout/fr-001-page changed  e2e/checkout.spec.ts:3
```

**Renew a stale review.** Look at what changed since the review was recorded, then run the same command again. Only that
makes the review current, passing tests do not:

```sh
git log -1 --format=%h -- specs/001-checkout/reviews.json     # the commit of the last review, such as 1a2b3c4
git diff 1a2b3c4 -- e2e/checkout.spec.ts specs/001-checkout/
specknit scenarios approve --feature checkout --scenario "The payment is accepted"
```

If the file has several reviews, `git log -p` on it shows which commit has yours.

**What counts.** The ID, revision, title and text of the requirement; the name, kind, `Applies`, contract and projects of the
scenario; the content of the contract; for each linked test its ID, file, name and source; and [what the test relies
on](#what-a-test-relies-on), such as helpers, hooks and fixtures. White space in a text does not count, nor do white space and
comments in code. Other tests in the file, line numbers, the order of the table and the column Reviewed do not count either.

**When it is not certain.** The review is `unverifiable` if the source of a test cannot be isolated, for example because
`test.each` or a macro makes the test, the function is declared elsewhere, or no runner in `specknit.toml` knows the file. The same
is true if an import on the way cannot be resolved. Such a scenario cannot be approved either.

**Older reviews.** A `reviews.json` with version 1 does not say what the tests relied on. Its reviews are `unverifiable`, also if nothing changed. Nobody can
fill that in afterwards. Look at each one again with `specknit scenarios approve`, whose preview now lists the inputs.

**Names and IDs.** A scenario is found by its exact name. If a name repeats, or if you want to be able to change it, add a
column `ID` with a value such as `S001` for each line and use that for `--scenario`. When a scenario without an ID gets a new
name, its review is listed as one without a scenario, and the next review of the feature drops it.

**Rely on it.** One test for two outcomes makes both unclear until somebody reviewed them. By default, a "yes" under Reviewed is
enough for that. To accept only a current review, set this in `specknit.toml`:

```toml
[scenarios]
require_current_review = true
```

An existing project can record reviews first and turn this on when `specknit scenarios` shows no missing ones. A "yes" stays
visible as a note, but it is never turned into a review: nobody knows which tests it was about. The state of a review does
not change the exit code by itself.

**Who made it.** `reviews.json` says what was reviewed, not by whom. Whoever can change the file can claim a review. If that
matters, protect it with [approvals](#approvals), for example with `paths = ["specs/*/reviews.json"]`. A review then counts
once the file is signed with `specknit approve`.

### Review of assertions

A test can pass, run the right code and still check the wrong outcome. The skill `/specknit-review-tests` looks for that in
Claude Code:

```text
/specknit-review-tests --feature auth
/specknit-review-tests --requirement auth/fr-001
/specknit-review-tests --base origin/main
```

It starts a reviewer with a fresh context, which gets the scope and not the story of the change. The reviewer first splits
each requirement into conditions, then looks for their assertions in all linked tests and their helpers, and opens the
production code last. For a lockout after three invalid codes, whose test only looks for an alert, it reports (shortened):

| Condition | Verdict | Evidence | Smallest useful check |
|---|---|---|---|
| The third invalid code disables the input | missing | tests/otp.rs:15 checks a message. The first invalid code already sets it | the input is disabled after the third code |
| At 60 seconds the input is available again | missing | none | the input is enabled at 60 seconds |

- A condition is `covered`, `partial`, `missing`, `contradictory` or `inconclusive`. Tests that check different parts add up.
  A helper that cannot be read never counts as coverage. What the spec leaves open is listed as a question.
- With `--base`, changed tests count also if their requirement did not change.
- It changes no files and runs no tests. The last test results and **Reviewed** are shown apart, and `trace` and `verify`
  do not know about it. `/specknit-converge` turns the gaps into tasks if the report is in its conversation.
- If no fresh reviewer can be started, the report says so.
- It is the opinion of a model. Two runs can differ, and it uses tokens. The CLI itself calls no model.

[`tests/fixtures/test-review`](tests/fixtures/test-review) is a project to try it on, with the expected findings.

#### What a test relies on

A test can stay the same to the byte and lose its assertion, because it was in a helper. So specknit follows the source from the test,
without running it:

| Tests | Followed |
|---|---|
| Vitest, Playwright | The helpers, constants and hooks that the test uses or that run around it, through imports, re-exports, aliases of `tsconfig.json`, `package.json` and Vite, and packages of the workspace. Fixtures, mocks and `__mocks__`, snapshots, files that a string names unless Git ignores them, and the configuration of the runner with its setup files |
| Rust | The items of the file that the test names, and the whole files of the modules that they refer to, also in other crates of the project. Files in `include_str!` and the like |

- **The code under test does not count.** That is each file with a tag for an implementation, together with what it imports. A review is about
  the tests, and the results of the tests are about the code.
- **Single declarations** are compared where they can be told apart. A change of another helper in the same file does not matter.
- **Packages from a registry** count by their name only.

A stale review names the input and the way to it, for example `test/pay.test.ts → test/expect.ts`.

**What the source does not say.** An import with a computed name makes the review `unverifiable`. Other things leave no trace: a path that
is computed for reading a file, any file that a Rust test reads at run time, a module that is loaded only for its effect, and matchers that a
plugin adds. Declare them, and `of` names the files that rely on them:

```toml
[[scenarios.inputs]]
of = ["test/plugins.ts"]
paths = ["test/plugins/*.ts"]
```

Files that are added, changed or removed under `paths` then count. The gate uses the same inputs to find out which results are too old
and [what a change affects](#only-what-a-change-affects).

### Edge cases

A requirement can have passing tests and still leave something open. "At least $10" says nothing about $10.001, or about
the same request twice. `/specknit-edges` looks for such cases, before the plan or in a feature that exists:

```text
/specknit-edges --feature withdrawals
/specknit-edges --requirement withdrawals/fr-001
```

It proposes concrete inputs, each with the result that your documents define and where they do, or with a question if they
allow several. It changes nothing before you answer. Then the decisions go into `edges.md`, and accepted cases into
[`scenarios.md`](#scenarios) as well:

```markdown
| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |
|---|---|---|---|---|---|---|---|
| Withdraw $10.001 | FR-001 | accepted | It is rejected | spec.md#clarifications | | Ada | 1-3f2a9c1b |
| Submit the same withdrawal twice | FR-001 | open | One withdrawal or two? | | | | 1-3f2a9c1b |
| Withdraw on a leap day | FR-001 | dismissed | | | Dates do not matter here | Ada | 1-3f2a9c1b |
```

`specknit edges` joins both documents with the trace, offline and without a guess:

| State | Meaning |
|---|---|
| covered | A scenario has the case, and its tests are linked to the current revision of the requirement |
| missing | The result is defined, but the scenario or a test is absent |
| unresolved | Nobody has decided it, or the line lacks something, such as the reason of a dismissal |
| dismissed | A person decided against it, with a reason and a name |
| not applicable | It cannot happen here |

- Covered does not mean passed. The results of the tests are shown next to the state and do not change it.
- **Checked against** is a fingerprint of the requirement, which the output shows. When the revision or the text changes, the
  case needs another look.
- `/specknit-clarify` asks the open questions, `/specknit-tasks` makes a task for each missing case, and the output names
  the tasks that quote it. Repeat the analysis as often as you like: it starts from what is there.
- The exit code is `1` while a case is missing, unresolved or needs another look. [`specknit gate`](#one-gate) looks at `edges.md` too.

## From an existing application to a new one

An application is going to be built again, by people who start from an empty repository and know nothing about the old one.
This takes two workspaces that never meet:

| | Analysis workspace | Target workspace |
|---|---|---|
| Has | requirements with their evidence, the baseline, decisions, test results of both systems | the exported documents, later the code |
| Can read | the application that is studied | nothing of the analysis |
| Who | the owner, the analysis session, QA | the implementers and their sessions |

Create the analysis workspace as a repository of its own. Start its Claude Code session with access to the application, and the
sessions of the implementers on another account, machine or container without it: no shared directory, no common
repository, no connector and no memory that knows both. A project on claude.ai shares its memory and files between sessions, so do
not use one for both. specknit checks documents. It cannot enforce who has access to what, and does not certify that a
rewrite respects the rights or rules of others.

1. **Extract.** `/specknit-extract ../shop` reads the application, without changing, installing or running anything, and writes
   requirements by what users can do. The private ledger `.specify/extraction/evidence.md` says where each one comes from:
   observed, documented, inferred or unknown. `inventory.md` next to it lists routes, flows and variants, and what became of them.
   You approve each requirement. `specknit extract` shows what is open. It cannot know what nobody wrote down.
2. **Freeze.** `specknit baseline create original`, see [Baseline](#baseline).
3. **Edit the target** in the same `specs/`. Raise the revision of a requirement whose meaning changes, and give additions new
   numbers. The technology of the target goes into the constitution and into accepted [decisions](#stack-and-decisions), and
   changes no requirement.
4. **Hand over.** `specknit export --spec-only --out ../handoff`, see [Export](#export).
5. **Implement**, as a separate step in the target workspace: copy the documents there, run `specknit init`, and go on with
   `/specknit-plan`.
6. **Compare** both systems when the new one runs, see [Parity](#parity).

### Baseline

`specknit baseline create original` stores the documents of all features in `.specify/baselines/original.json`. It refuses if the
ledger has requirements without an approval, and never replaces a baseline. The file is all that is needed later, so a rebase or
a deleted branch does no harm. Commit it.

```text
$ specknit baseline diff original
specs/ compared with the baseline original

preserved
  req:registration/fr-001#1  FR-001: Hidden fields

modified
  req:registration/fr-002#1 → req:registration/fr-002#2  FR-002: Password length

added
  req:registration/fr-005#1  FR-005: Referral code

intentionally removed
  req:registration/fr-003#1  FR-003: Fax number
      reason: Nobody sends a fax (Ada)

unexplained
  ✘ req:registration/fr-004#1  FR-004: Required fields is missing without a decision
```

Removals, renames and splits go into the table in `.specify/baselines/original.md`. A removal needs a reason and a name. A scenario that
a preserved requirement had and lost counts as a loss, too. A text that changed at the same revision is marked. The exit code is `1` while
something is unexplained. Requirements and `scenarios.md` are compared, other prose is not.

### Export

```toml
[export]
aliases = ["Acme Shop", "acme.example", "acme-storefront"]
```

```sh
specknit export --spec-only --preview            # every document as it would be handed over, and all findings
specknit export --spec-only --out ../handoff     # the same, then a question to you, then the directory
specknit export check ../handoff                 # without the analysis: are the documents ready?
```

- **What goes along**: `spec.md`, `scenarios.md`, `edges.md` and Markdown contracts of each feature, the constitution, and accepted
  decisions. Plans, tasks, reviews, `stack.md` and other decisions stay, and the output names them. Any other file and every symbolic
  link blocks the export.
- **What is removed**: who asked for a feature and when, clarifications, reviews, who decided what, and cases that do not apply.
  Features, requirements and decisions are numbered anew and every revision becomes `#1`, because a gap or a `#2` would tell that
  something was there before. References and links follow. One that leads outside blocks the export.
- **What is searched for**: the aliases, and the paths and identifiers in backticks in the ledger, in names of files, text,
  comments and links, in any spelling. Phrases such as "the old site" block as well. Words that can be harmless are listed for you.
- **What must be decided**: the baseline has no unexplained loss, and there is no open question, scenario or edge case.
- **What only you can see**: a copied text of the interface, or a description that gives the source away. The export shows everything
  on the terminal and asks. An agent cannot answer, and there is no option to skip it.

The directory has to be new or empty and outside of the repository, and gets all documents or none. Nothing is started
afterwards. `export check` calls the documents ready or not, and does not evaluate an implementation: `trace` and `gate` do that as
always, and fail until there is one.

### Parity

One Playwright suite in the analysis workspace, or in one for QA, runs against both systems as two projects with a different `baseURL`:

```toml
[parity]
baseline = ["original"]
target = ["rewrite"]
```

`specknit parity original` reads the results of [`verify.reports`](#several-reports) and runs no tests.

| Requirement | Has to pass on the first system | Has to pass on the second system |
|---|---|---|
| preserved | the tests of the requirement | the same tests |
| modified | the tests with the revision of the baseline, such as `test:registration/fr-002#1` | those with the current one |
| added | | its tests |
| removed | | the test in the column Absence of the decisions, unless it says `not observable` |

It tells unexpected differences, intended changes, missing decisions and missing evidence apart. Every project that is named needs a
result: a test that is missing, skipped or outdated makes the requirement `unverified`, and the exit code is not `0`. Nothing of this is in
the export, and the gate of the target does not need it. The tests for the old revision look `unwanted` to `specknit trace` in this
workspace, because the target does not want them.

## One gate

`specknit gate` answers the question before a merge or a release: do the requirements still hold? It brings together what
`trace`, `verify`, `scenarios`, `edges` and the recorded reviews say, and names everything that is wrong, not only the first
thing. It runs no tests, records nothing and changes no file.

```text
FAIL  full  1 of 1 requirements evaluated

req:checkout/fr-002#1  trace=pass  tests=failed  scenarios=open  edges=covered  review=stale
  ✘ tests.failed  test:checkout/fr-002#1 failed  test/pay.test.ts:5
  ✘ scenarios.open  "The card is declined" is open  specs/001-checkout/scenarios.md:5
      test:checkout/fr-002: failed
  ✘ review.stale  the review of "The card is declined" is about something else than now  specs/001-checkout/scenarios.md:5
      Look at the changes, and renew the review if the tests still check the outcome.
      `expectDeclined` in test/expect.ts changed  test/expect.ts:1
        test/pay.test.ts → test/expect.ts
```

| Verdict | Exit code | Meaning |
|---|---|---|
| `PASS` | `0` | All required checks passed |
| `FAIL` | `1` | There is a known defect |
| `ERROR` | `2` | Something could not be evaluated, for example because a report is missing. Known defects are still listed |

- **What counts.** Broken links and missing approvals in the whole project. For each requirement its tests, the outcomes that
  apply in `scenarios.md`, the cases in `edges.md`, and reviews that are no longer current. A missing review is a defect only with
  [`scenarios.require_current_review`](#reviews-of-scenarios).
- **What is optional.** A feature without `scenarios.md` or `edges.md` passes, and the check is shown as `not_configured`. To demand
  the documents, set `gate.require_scenarios` or `gate.require_edges`, for both profiles or for one.
- **Covered is not passed.** An edge case can be covered while its test fails. Both are shown.
- **Results have to be newer** than everything that the test [relies on](#what-a-test-relies-on), test data included.
- `lint` and `untraced` are about documents and files and stay commands of their own.

`--json` has every evaluated requirement with the state of each check, and a stable `code` for each finding. `--html-report` and
`--github-actions` work as for `verify`, see [Reports](#reports).

### Only what a change affects

In a large workspace, a pull request should not wait for the tests of every package:

```sh
specknit tests --base origin/main   # which packages to test, and the commands. Run them
specknit gate --base origin/main    # evaluates the affected requirements
```

The working tree is compared with the merge base. A requirement is evaluated, in full, if one of these changed:

- its definition or its links, the scenarios, edge cases or reviews of its feature, or the contract of one of its scenarios
- the package with its code or tests, or a package that this one depends on
- a file that its code or tests import, directly or through others, before or after the change
- a requirement that it relies on

The output gives the reason for each one. Reports of other packages are not needed and not looked at. The links are always checked
for the whole project.

**In doubt, everything is evaluated,** and the output says why:

| Reason | What to do |
|---|---|
| A file outside of all packages changed that is no document, such as the lock file or a workflow | Nothing, it can affect everything |
| The project is no pnpm workspace, and more than documents changed | Nothing. A Rust project is one unit, because its tests start programs that the source does not name |
| The base cannot be compared | Fetch it, in CI with `fetch-depth: 0` |
| A file of `impact.global_inputs` changed | Nothing |

Markdown in a package counts like its code, because the application may show it or load it, except for names such as `README.md` and
`CHANGELOG.md`. Markdown elsewhere is a document. Say it if that is wrong:

```toml
[impact]
documentation = ["apps/web/notes/**"]     # affects nothing
runtime_inputs = ["apps/web/public/**"]   # affects its package and what depends on it
global_inputs = ["pnpm-lock.yaml"]        # affects everything
```

If several lists have a file, the lowest one here counts. The reasons in the output name the pattern.

**Files that belong to a requirement** although no tag and no import says so, such as a schema or the texts of a CMS, go into
`bindings.toml` next to its `spec.md`:

```toml
[[bindings]]
requirements = ["FR-001"]                               # or a whole ID, without a revision
implementation = ["apps/web/src/registration/**"]       # a part of it
inputs = ["schemas/bootstrap.json"]                     # it relies on this
```

A change of such a file selects the requirement in `gate --base` and `tests`, and counts in `impact`, `review` and `context --brief`. It is a claim
and no evidence: the requirement still needs its tags. `specknit lint` finds bindings that lead nowhere. The kind of a reason in the
JSON says how sure it is:

| Relation | `kind` in the gate |
|---|---|
| Link of the trace | `definition`, `removed_link`, `file` with a single step, `relies` |
| Ownership, a claim | `bound` with the relation `ownership` |
| Dependency | `file` with a longer way, `package`, `unresolved`, and `bound` with the relation `dependency` |
| What was executed | never a reason, see [Execution evidence](#execution-evidence) |

An import that cannot be resolved selects its requirement with every change that is not only one of documents. If a change affects
nothing, such as a corrected README, the gate passes, but it begins with `NO IMPACT` instead of `PASS`. In the JSON and the step outputs,
`evaluation` is then `no_impact` and not `evaluated`. Set `gate.require_evaluation` to refuse that for files that always need a requirement.

**A part is not the whole.** The output gives the number of requirements that were left out, and what nobody declares is not found: a test
that needs another package without an import or a dependency in `package.json`. Run all tests and `specknit gate` without `--base`
on `main`, on a schedule and before a release. The [example](examples/turborepo#in-ci) has a workflow with both.

Each entry of [`verify.reports`](#several-reports) needs its `root`. Without it, a missing report could be about any package, and
the gate asks for it.

**What it saves.** `mise run benchmark` generates a workspace with 40 packages, 200 requirements and 2,000 tests, 10 packages
of which share a test helper. These are the counts, with the times of one machine:

| Run | Requirements | Reports | Files parsed | Time |
|---|---|---|---|---|
| Everything | 200 | 40 | 42 | 1.7 s |
| One package changed | 5 | 1 | 82 | 0.7 s |
| The shared helper changed | 50 | 10 | 82 | 1.0 s |

With a base, imports are followed on both sides, so more files are parsed. The larger gain is that the tests of the other packages do
not have to run.

## Configuration

`specknit.toml` in the root of the project has the settings that a team shares. The file is optional.

```toml
# shared by both profiles
[reports.github_actions]
enabled = false

[profiles.local.lint]
fail_on = "error"

[profiles.ci.lint]
fail_on = "warning"

[profiles.ci.reports.github_actions]
enabled = true
```

| Setting | Values | Default |
|---|---|---|
| `lint.fail_on` | `"error"`: only errors make `lint` fail. `"warning"`: warnings do too | `"error"` |
| `reports.github_actions.enabled` | `true` has the effect of `--github-actions`, see [Reports](#reports) | `false` |
| `reports.codeowners.enabled` | `true` shows who owns the findings, see [Code owners](#code-owners) | `false` |
| `reports.codeowners.format` | `"github"` or `"gitlab"`. Required to enable the lookup | none |
| `reports.codeowners.path` | The file to use, relative to the root of the repository | the platform's locations |
| `approvals` | Who has to approve which files, see [Approvals](#approvals). The same in both profiles | not enabled |
| `scenarios.require_current_review` | `true` accepts only [recorded reviews](#reviews-of-scenarios) that are current, not the column Reviewed. The same in both profiles | `false` |
| `scenarios.inputs` | A list of tables with `of` and `paths`: files that tests rely on although their source does not say so, see [What a test relies on](#what-a-test-relies-on). The same in both profiles | none |
| `impact.documentation`, `impact.runtime_inputs`, `impact.global_inputs` | Lists of patterns that say what a change of a file means, see [Only what a change affects](#only-what-a-change-affects). The same in both profiles | none |
| `gate.require_scenarios`, `gate.require_edges` | `true` makes `specknit gate` fail for a feature with requirements and without `scenarios.md` or `edges.md` | `false` |
| `gate.require_evaluation` | A list of patterns, such as `"src/**"`. `gate --base` fails if such a file changed and no requirement was evaluated | none |
| `export.aliases` | Names of a studied application that no exported document may contain, see [Export](#export). The same in both profiles | none, which blocks the export of a project with a ledger |
| `parity.baseline`, `parity.target` | The test projects that ran against each of two systems, see [Parity](#parity). The same in both profiles | none |
| `untraced.strict` | `true` has the effect of `--strict`, see [Files without a requirement](#files-without-a-requirement) | `false` |
| `verify.reports` | A list of tables with `runner`, `results` and `root`, and for the runner `specknit` also `source`, `projects` and `shards`, see [Several reports](#several-reports). The paths start at the root of the project. The options of `verify` or a list in the profile replace the whole list | The default reports that exist |
| `verify.evidence.path` | The directory with [execution evidence](#execution-evidence), relative to the root of the project | none |
| `verify.evidence.min_hit_percent` | The smallest share of hits, from 0 to 100 with up to two decimals. Needs a `path` | none, gaps are only shown |

The profile is `local` unless you pass `--profile ci`, also in CI. A workflow opts in, and the same command reproduces
the result on your computer:

```yaml
- run: specknit --profile ci lint
- run: specknit --profile ci trace
- run: specknit --profile ci gate
```

A value comes from the first place that has it: the options of the command (`--github-actions`, `--no-github-actions`),
the selected profile, the shared tables, the default. `specknit check` shows the file it found, the profile and the
resulting values. An unknown key or an invalid value is an error, exit code `2`, in either profile.

If a project has no `.specify/`, the nearest directory upwards with a `specknit.toml` counts as its root.

## Monorepos

A pnpm workspace, with or without Turborepo, is one specknit project: `.specify/`, `specs/` and `specknit.toml` are in
the root. Any package can implement or test a requirement, and the commands give the same result in every directory.

Ignore what the test runners generate, such as `.turbo/`, `test-results/` and the directories of the test reports.
specknit and flashtrace skip what `.gitignore` or `.ignore` hides. `specknit check` names generated directories that are
traced.

In a pull request, [`specknit tests` and `specknit gate --base`](#only-what-a-change-affects) take only the packages that the change
affects.

[examples/turborepo](examples/turborepo) has an app, a shared package and a package with end-to-end tests. Its README
explains the setup, and CI runs it.

## Reports

`lint`, `trace`, `verify`, `gate` and `untraced` can publish the report they print, and [`matrix`](#matrix) can write it as HTML. What they print stays the same.

`--html-report FILE` writes the full report as one HTML file without external assets. An existing file is replaced.
`verify` does not count such a report as a changed source file.

`--github-actions`, or the setting in [`specknit.toml`](#configuration), appends to the files that GitHub Actions
provides:

- **Run summary** (`$GITHUB_STEP_SUMMARY`): the outcome, the key counts and up to 20 entries. The full report is in the
  log of the step.
- **Step outputs** (`$GITHUB_OUTPUT`), for conditions in later steps:

  | Output | Values |
  |---|---|
  | `ok` | `true` when the outcome is `clean`, otherwise `false` |
  | `outcome` | `clean`, `defects` or `error`, equal to the exit codes `0`, `1` and `2` |
  | `evaluation` | only of `gate`: `evaluated`, [`no_impact`](#only-what-a-change-affects), `no_requirements` or `not_started` |

A destination whose variable is not set is skipped. If a destination cannot be written, the command names it, writes the
others, and exits with `2` unless it found defects. Wrong arguments are rejected before anything is published.
If `specknit.toml` is broken, only the destinations given as options record the error.

```yaml
- name: Verify requirements
  id: specknit_verify
  run: specknit verify --github-actions --html-report specknit-verify.html

- name: Upload verification report
  if: ${{ always() }}
  uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
  with:
    name: specknit-verify
    path: specknit-verify.html

- name: Handle verification findings
  if: ${{ always() && steps.specknit_verify.outputs.outcome == 'defects' }}
  run: echo "See the verification report in the run summary."
```

### Code owners

With a `CODEOWNERS` file, the reports can show whom to contact about a finding:

```toml
[reports.codeowners]
enabled = true
format = "github"

[profiles.ci.reports.codeowners]
format = "gitlab"
```

- `lint` shows the owners of the file with the finding, `trace` those of the spec or code with the defect, and `verify`
  those of the test's source file. They are in the HTML reports and in the `--json` output of `lint` and `verify`. What
  `trace` prints stays the same as flashtrace's output.
- Without `path`, GitHub's order is `.github/`, the root, `docs/`, and GitLab's is the root, `docs/`, `.gitlab/`. All
  paths start at the root of the repository, also if the project is a subdirectory of it. A profile inherits `path`, so
  if you set it and the profiles differ in `format`, set it in both.
- On GitHub the last matching rule counts. On GitLab that applies in each section, and the report names the section.
- A missing file or a line that the platform would ignore gives a warning on the error stream and in the reports.
- Owners are shown as written in the file. They never change the outcome or the exit code.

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

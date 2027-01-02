# Contributing

A change of behaviour starts in the spec: `specs/` has the requirements, and `.specify/memory/constitution.md` the
principles. `.specify/memory/stack.md` has the technologies, and `.specify/memory/adr/` the reasons for some of them. Tag the
code and the test with the ID of the requirement. Edit templates and skills in `assets/`, never the installed copies, and run
`cargo run -- init --claude-md --hooks` afterwards. `cargo run -- init --diff` shows before what changes.

This repository has the [policy](docs/verification/policies.md) `standard`. Each requirement needs a passed test and a line in the
`scenarios.md` of its feature: what a user can observe, and the test that shows it. Leave **Reviewed** at `no`, unless you are a person
who has read the test.

## Run the checks of CI

[mise](https://mise.jdx.dev/getting-started.html) installs the tools and runs the checks. Its version, the versions of the
tools and the commands are in `mise.toml`, and CI uses the same file:

```sh
mise trust     # once: allow the mise.toml of this repository
mise install   # Rust, nextest, flashtrace, Node.js, pnpm and the scanners
mise run ci    # all checks, except for the packages
```

Scripts are files: those of the tasks are in `scripts/tasks/`, and those of the workflows in `scripts/ci/`. Only the jobs
that publish have theirs in `release.yml`, because they check out no code.

`mise tasks` lists the tasks. Each one also runs alone:

| Task | What it checks |
|---|---|
| `mise run lint` | formatting, Clippy, documentation, and that `mise.toml` and `Cargo.toml` have the same versions |
| `mise run reporters` | the npm packages in `packages/`: types, build, and tests with real runners |
| `mise run site` | the website in `site/`: build, and tests in a browser. It installs the Chromium of Playwright, unless `CHROMIUM_PATH` names another one |
| `mise run test` | all tests in Rust. Arguments go to nextest: `mise run test -- npm` |
| `mise run dogfood` | specknit with its own specs, no new files without a requirement, and the installed copies. Run `git fetch origin main` before |
| `mise run evidence` | the same tests, and which one ran which code. CI runs them only like this |
| `mise run evidence-checks` | that this evidence finds what it should. Needs the results of `evidence` |
| `mise run benchmark medium` | nothing. It measures `specknit gate` in a generated workspace, or in a project if you name its directory, see [`benches/`](benches/README.md). Not part of CI, except for the counts of `small` in `tests/scale.rs` |
| `mise run security` | `secrets`, `dependencies` and `workflows`, which are also tasks |
| `mise run package x86_64-unknown-linux-musl` | the release archive on Linux. Needs `musl-tools`, or Docker for `x86_64-unknown-linux-gnu` |
| `mise run reporters-packed` | the reporters, packed for npm, with the lowest supported and the current runners |
| `mise run npm` | the npm packages with the executables from the archives in `dist/`, on Linux. Needs `mise run package x86_64-unknown-linux-gnu` before |

`mise run dogfood` needs results that are newer than the sources, so run `reporters`, `site` and `test` (or `evidence`) again after each change.

The tests in Rust run on Linux and macOS, and need no other system. CI uses Linux, and runs `lint` and `test` on macOS only
[before a release](#release), because the code has few parts that depend on the system. A test that needs a terminal, or must not have one, uses
`run_with_terminal` or `run_without_terminal` of `Sandbox`: the programs `script` and `setsid` are not the same on macOS. If a test can only run
on Linux, leave it out with `#[cfg(target_os = "linux")]` and say why in a comment.

mise is only for the development. `cargo build` and `cargo test --locked` work without it, with the minimum Rust version or a
newer one. CI has no job for that: it uses the minimum version itself, as `mise run lint` compares `mise.toml` with `Cargo.toml`.

`[lints.clippy]` in `Cargo.toml` adds single checks to Clippy's default groups. Add another one
when it finds real problems here and few false ones, not a whole group such as `pedantic`. An exception is an
`#[expect(..., reason = "...")]` at the code it is about.

`clippy.toml` forbids direct writes in `src/`, because a link in a project can lead out of it. Use the functions of
`src/files.rs`, which check the path.

### Which jobs run

CI runs only the jobs that a change can affect, in a pull request and on `main`. `lint`, `web`, `site`, `test` and `dogfood` always run, because
the tests and `mise run dogfood` read the whole repository. The job `changes` selects the others with
`scripts/ci/changes.sh`, and its summary names a file for each job that runs. The script lists the files that need fewer jobs;
**a file that it does not know needs all of them**. See what a branch needs:

```sh
scripts/ci/changes.sh origin/main quick   # in the pull request
scripts/ci/changes.sh origin/main         # after the merge
```

A change of the program or its tests can affect every job. In a pull request it selects none of the others: `monorepo example`
and the packages wait for `main`, where a failure has to be repaired next. A change of the packaging,
the example or CI itself still selects its jobs in the pull request.

The workflow `Nightly` runs everything except for macOS, and the job `independent run`, which nothing else selects: all tests once more on one
machine and without instrumentation. The job `ci` then compares what the gate says about both runs. To see it before the merge, start
[Nightly](https://github.com/Mkots/specknit/actions/workflows/nightly.yml) by hand on the branch.

A new commit of a pull request cancels the run of the last one. A release always runs everything. To do so without a
release, start the [Release workflow](https://github.com/Mkots/specknit/actions/workflows/release.yml) by hand on the branch: it
publishes nothing.

The job `ci` has the result of all jobs and is the one that `main` requires. It fails if a job failed, was cancelled, or
was skipped although the change needs it. Add a new job to its `needs`, and to `changes` if it does not always run.

### Advisory review

[cargo-squint](https://github.com/AndyGauge/cargo-squint) suggests newer ways to write Rust. It is not part of CI, and a
suggestion is not a defect. Keep the version, so that two runs compare:

```sh
cargo install cargo-squint --version 0.2.0 --locked
cargo squint --no-typed --format plans
```

Before you follow a suggestion, check that it works with the minimum Rust version and with the type at hand. Version
0.2.0 is known to be wrong about `file.metadata()?.len() > 0` in `src/publish/github.rs`: `Metadata` has no `is_empty`.

## Areas

specknit is one binary with three areas. `src/cli/areas.rs` says which command belongs where, and a test fails if a new one has
no area.

| Area | Modules in `src/` | Priority |
|---|---|---|
| **Core**: check requirements, code and tests | `trace`, `lint`, `verify`, `runners`, `gate`, `review`, `impact`, `affected`, `inputs`, `test_plan`, `query`, `matrix`, `untraced`, `scenarios`, `edges`, `lifecycle`, `approval`, `config`, `check`, `status`, `scaffold`, `adoption` | Highest |
| **Delivery**: specify, plan and build with an agent | `feature`, `context`, `task_graph`, `claim`, `ledger`, `auto`, `memory`, and the skills in `assets/` | High |
| **Migration**: from an existing application to a new one | `extract`, `baseline`, `export`, `parity` | Maintained, without extensions |

The other modules serve all areas. Core MUST work without the other two: it needs no agent, no skill and no plan.

**What is stable.** Before 1.0 a minor version may break something, see [Versions](#versions). How much care it takes depends on
the area:

| Area | What scripts and projects can rely on | A break needs |
|---|---|---|
| Core | Commands, options, exit codes, the fields and codes in JSON, `specknit.toml`, the [report format](schemas/README.md), and the documents that are checked | A minor version, a note in `docs/migrations/`, and an error that names the way out where the old form is still met |
| Delivery | Commands, exit codes and the documents in `specs/` and `.specify/memory/` | A minor version and a note in `docs/migrations/` |
| Migration | Exit codes, and files that specknit wrote itself stay readable | A note in the release |

## Find your way around the code

A command goes through the same steps: `cli` parses the arguments, finds the `project` and loads the `config`. The
command computes a report. `output` prints it, and `publish` writes it to the other destinations. The `mod.rs` of a
directory is the entry point, and its submodules are private unless another module needs them.

A command that evaluates requirements, code or tests makes one `Snapshot` and gives it to the evaluators. They ask it for all facts and load nothing
themselves, see [ADR-0009](.specify/memory/adr/0009-ask-one-snapshot-for-everything-about-a-project.md).

The modules are in layers. One uses only those of its own layer and of the layers below it, and `tests/layers.rs` checks that. A new module gets
its place in `src/lib.rs`. All of them are private: what a test needs is named in `src/testing.rs`, see
[ADR-0010](.specify/memory/adr/0010-order-the-modules-in-layers-and-keep-them-private.md). From the top to the bottom:

**Presentation**, the command line:

| Module in `src/` | Responsibility |
|---|---|
| `cli/` | arguments (`args`), the areas of the commands (`areas`), options that override settings (`overrides`), dispatch and exit codes |

**Application**, the commands:

| Module in `src/` | Responsibility |
|---|---|
| `adoption/` | what an existing project has recorded as not covered: the file and what it excuses (`record`), the numbers (`report`). `gate/adoption.rs` makes findings of the rest |
| `affected/` | the requirements that a change affects, with the reasons (`mod.rs`), and the files that lead to them on both sides (`reach`). For `gate` and `tests` |
| `auto/` | the record of an implementation loop (`record`), what stands in the way of it (`preflight`), the working tree (`snapshot`) and what a task may change (`scope`), attempts (`attempts`), outdated acceptances (`stale`), going on (`resume`), the end (`closing`), and the next step (`status`, `report`) |
| `baseline/` | the file of a baseline (`snapshot`), the private table of what was removed, renamed or split (`decisions`), the comparison, and how it is shown (`report`) |
| `claim/` | `specknit claim`: the plan, settings and inputs of the main branch of the remote (`base`), one change with its retries (`mod.rs`), and how it is shown (`report`) |
| `check.rs` | `specknit check`, which asks the other modules |
| `config/` | `specknit.toml` as written (`file`), and the effective settings of a profile (`resolve`), and what they mean for `verify` and `scenarios` (`evaluators`) |
| `context/` | the tasks (`tasks`) and the parts of the design (`sections`) for an agent, and how it is shown (`report`). The brief of a change (`brief/`), its size (`limit`) and its Markdown (`report`) |
| `edges/` | the table in `edges.md` (`table`), the state of each case, and how it is shown (`report`) |
| `export/` | what can be handed over (`collect`), without its history (`clean`) and with new numbers (`rewrite`), the search for private names (`private`), what a document may consist of (`form`), the check without other sources (`check`), and how it is shown (`report`) |
| `extract/` | the private ledger and inventory (`ledger`) held against the requirements, and how that is shown (`report`) |
| `feature/` | names and ID groups (`naming`), the active feature and its lock (`active`), new documents (`documents`), status and next step (`workflow`) |
| `gate/` | one verdict from the evaluators of the other modules, which it does not repeat: the part to evaluate (`scope`), their answers as findings (`findings`), what the policy demands (`obligations`), what is known about each requirement (`evidence`), what became of requirements that are gone (`removed`), and how it is shown (`report`) |
| `impact/` | what follows from a change, what a change of a file means (`settings`), and how it is shown (`report`) |
| `lint/` | files and their items (`document`), what a line is (`syntax`), rules for a document (`rules`), for the project (`groups`) for the bindings (`bindings`), for the history of requirements (`changes`) and for the stack and decisions (`memory`), findings (`report`) |
| `matrix/` | the gaps of each requirement, and how they are shown (`report`) |
| `memory/` | links and what they lead to (`links`), `stack.md` (`stack`), one decision (`adr`), all of them and `specknit adr` (`register`), what belongs to a piece of work (`relevant`) |
| `parity/` | the results of two environments held against a baseline and the target, and how they are shown (`report`) |
| `policy_diff/` | what a change does to the checks themselves: the settings (`settings`), the documents (`documents`), and how it is shown (`report`) |
| `query/` | the answer to `specknit query`, and how it is shown (`report`, `mermaid`) |
| `reporter/` | `specknit reporter`: checks for authors of a reporter, with the cases of the conformance suite (`cases`) |
| `review/` | requirements that changed since a revision, which of them are one recorded change (`recorded`), and how it is shown (`report`) |
| `revision/` | texts that changed while the revision stayed the same (`mod.rs`), a new revision in the document (`bump`), what a person confirms (`confirm`) and its file (`record`), and how it is shown (`report`) |
| `scaffold/` | `specknit init` as a plan and its execution (`init`), differences (`preview`), the manifest and what may be updated (`manifest`), the modes with their skills and policy (`setup`), the block in `CLAUDE.md` (`claude_md`), the bundled templates and skills |
| `scenarios/` | the scenarios of a feature and their evidence, what a review is about (`snapshot`), `reviews.json` (`record`), the state of a review (`review`), `specknit scenarios approve` (`approve`), and how it is shown (`report`) |
| `status/` | what `gate`, `matrix`, `review` and `query` say, in one place: the numbers (`mod.rs`), the problems and the next steps (`problems`), one requirement with the reasons for its state (`explain`), and how both are shown (`report`) |
| `task_graph/` | the tasks of one or of all features in one list (`joint`), who waits for whom (`order`), broken plans and points to review (`problems`), groups and waves (`schedule`), and how they are shown (`report`, `mermaid`). The parser is in `context/tasks` |
| `test_plan/` | the selection of packages, the scripts, tasks and expected reports (`repository`), the commands (`commands`), the units for CI (`execution`), and how it is shown (`report`) |
| `untraced/` | files that lead to no requirement, the filter `.specknitignore` (`exclude`), what flashtrace does not see (`walk`), and how it is shown (`report`) |

**Engine**, one view of a project:

| Module in `src/` | Responsibility |
|---|---|
| `inputs/` | what a test relies on: the walk through the files (`mod.rs`), their content and fingerprints (`files`), and what a parsed file leads to in Rust (`rust`) and in JavaScript and TypeScript (`javascript/`) |
| `snapshot.rs` | one state of the project for all evaluators: its trace, the results, the tests and what they rely on, each loaded on first use |
| `trace/` | running flashtrace (`analysis`), the limits of a feature (`scope`), its text and JSON (`view`), what `verify` needs (`evidence`), requirements with their text and links (`requirements`), the references between them (`graph`), finding them by name or file (`lookup`), findings (`report`) |
| `verify/` | test reports (`source`), which of them make a whole (`reports`), whether they are about the present files (`freshness`), whose content is in `fingerprint`, whether what a single test relies on is still the same (`relying`), the results behind a tag (`matching`), the verdict on it (`evaluation`), what a retry means (`retries`), findings (`report`), the state of each tag without a verdict (`inspection`), the source of each test (`declarations`), what each test executed (`execution/`) |

**Domain**, what a project can write down:

| Module in `src/` | Responsibility |
|---|---|
| `approval/` | who may approve what (`policy`), the protected files (`scan`), one signature (`signature`), `specknit approve` (`sign`), the comparison with a trusted base, findings (`report`) |
| `bindings/` | `bindings.toml` of a feature: which files someone bound to a requirement. A claim and no evidence |
| `documents.rs` | how documents are written: lines that are no text, tables, and the table in `scenarios.md` |
| `ledger/` | the claims of tasks without Git: the format of an entry, what all entries say together (`state`), and who may claim what (`rules`) |
| `lifecycle/` | what became of requirements that were split, merged, moved, replaced or withdrawn: the model that `baseline` shares, `changes.toml`, and the way through the records |
| `policy/` | the rules that a policy of the gate has, and their strength for each level. `config/policy` reads the settings |

**Adapters**, the world outside:

| Module in `src/` | Responsibility |
|---|---|
| `remote/` | the branch with the claims: the only module that fetches and pushes, and only for `claim`. The signatures (`signature`) |
| `codeowners/` | lookup of owners, with one module for each dialect |
| `git.rs` | the merge base, the files changed since, a copy of the base, and the trusted base of the approvals |
| `publish/` | HTML files (`html`), GitHub Actions (`github`), safe Markdown (`markdown`) |
| `runners/` | the adapters of test runners, see below |
| `sources/` | the source files as they are parsed, each once: Rust (`rust`), JavaScript and TypeScript with their tests, modules and the configurations of runners (`javascript/`), and what was parsed, for a test (`observe`) |
| `workspace.rs`, `workspace/` | the packages of a pnpm workspace, and the tasks of Turborepo (`turbo`) |

**Foundation**, errors, names, files:

| Module in `src/` | Responsibility |
|---|---|
| `artifacts.rs` | recognizing files that specknit generated |
| `files.rs`, `error.rs` | safe file operations; errors, outcomes and exit codes |
| `ident.rs` | the grammar of IDs and group names |
| `output.rs` | text and JSON on stdout |
| `project/` | root of the project and the repository, fixed paths, the features in `specs/` |

Where a change goes:

- **A lint rule**: a variant of `Rule` in `lint/report.rs`, and the check in `lint/rules.rs`, or in `lint/groups.rs` if it
  compares features, or in `lint/memory.rs` for the stack and the decisions. A new pattern for a line belongs in `lint/syntax.rs`.
- **A way to rely on a file**: a step in `inputs/rust/` or `inputs/javascript/`. If it changes what recorded reviews hold, raise `VERSION`
  in `scenarios/record.rs`, because they become stale otherwise.
- **A check of the gate**: a finding in `gate/findings.rs`, from the evaluator that has the rule. The gate decides nothing by itself.
- **A rule of the policies**: a variant of `Rule` in `policy/`, its key in `config/policy.rs`, and what is absent in `gate/obligations.rs`.
- **A fact that several commands need**: a part of `Snapshot`. An evaluator takes the snapshot and never loads the project by itself.
- **A test runner**: an adapter in `runners/`, as described in the next section.
- **A report destination**: a module in `publish/`, a field of `Destinations`, a call in `publish()`, and the option in
  `cli/args.rs`. The commands do not change: they describe their findings with `Publish`.

- **The skill `specknit-extract`**: try it on the project in `tests/fixtures/rewrite/`, as its README says.
- **The skill `specknit-auto`**: try it on the project in `tests/fixtures/auto/`, as its README says. What can be computed
  belongs into `src/auto/` with a test, and not into the text of the skill.
- **The skill `specknit-review-tests`**: try it on the project in `tests/fixtures/test-review/`, as its README says. CI checks
  the expected findings, but calls no model.

## The invariants

`specs/054-invariants` has what specknit promises for all commands, such as the same result on every machine. The tests in
`tests/invariants/` try to break these promises, with one module for each.

- **You repaired a wrong pass**: add the attack to the module of its invariant.
- **You changed a requirement that an invariant relies on**: `specknit impact` names the invariant. Read it, and look whether its
  tests still attack the new behaviour.
- **You added a field to a JSON format with a version**: add it to the list in `tests/fixtures/invariants/`, so that it cannot get
  lost.
- **A property test failed**: it prints the smallest example and a seed. `PROPTEST_RNG_SEED=... cargo nextest run finds_what`
  repeats the same cases.

Each night, CI evaluates specknit on two runners, in the jobs `dogfood` and `independent run`, and the job `ci` compares their reports.

## The reporters for Vitest and Playwright

| Directory | Holds |
|---|---|
| `schemas/` | the format of a report: schema, specification and examples |
| `packages/reporter-core/` | what both reporters share, published as `@mkots/specknit-reporter-sdk` for [other reporters](docs/guides/writing-a-reporter.md) and bundled in both. `examples/node-test.mjs` is the example of the guide |
| `packages/vitest/`, `packages/playwright/` | the reporters |
| `src/runners/specknit.rs`, `src/runners/js_tests/` | the reader, and the way from a tag to the position of its test |

- Rust and TypeScript are tested with the same files in `schemas/examples/`. A new rule of the reader gets an example.
- The format changes as `schemas/README.md` says. Its version is not the version of a package.
- The packages have the version of `Cargo.toml`, which `mise run lint` compares.
- `pnpm test` runs what `pnpm run build` made. Its results are evidence for `specknit verify`, too.

## The documentation

A change of behaviour changes its page in `docs/` in the same pull request. The pages are specified in `specs/049-documentation/`, and
the website shows them at <https://mkots.github.io/specknit/docs/>.

- **One page for each subject.** Link to it instead of repeating it. The README is an introduction and links to the pages.
  It has at most 250 lines. A new command gets one line there.
- **Plain Markdown**, which GitHub shows as well: a heading, then a paragraph that says what the page is about, because search
  engines show its first sentences, up to 160 characters. Links go to files, such as `../verification/gate.md#only-what-a-change-affects`.
- **Something new** gets the line `*Since 0.4.0.*` in front of it, with the version that will have it. The website shows it as not
  released until `Cargo.toml` has that version.
- **A new page** goes into `site/src/docs/sidebar.ts`, too. If its heading says little without the navigation, such as "Modes", give it a title
  for search engines in `site/src/docs/titles.ts`.
- **Examples are tested** by `tests/documentation.rs`. A command has to exist, a block with the language `toml` is a `specknit.toml`
  unless its first line names another file, and a block with the language `text` is output of specknit, for which the test needs a
  project that prints it.
- `.ignore` hides `docs/` from the trace, so samples of IDs and tags can be written as they are.

`pnpm --filter @mkots/specknit-site dev` shows the pages while you edit.

## The website

`site/` is built with Astro. Its first page is specified in `specs/038-site/`. `pnpm --filter @mkots/specknit-site dev` shows it while you
edit. After a merge to `main`, the workflow `site.yml` tests and publishes it at <https://mkots.github.io/specknit/>. In the
settings of the repository, the source of GitHub Pages has to be "GitHub Actions".

- The texts, styles and scripts of a section are in its component in `src/components/`, with their tags. A file of its own is only for what
  something else than a component needs, or several components.
- A tag in the markup is `{/* [impl:...] */}`, which is not on the published page, unlike `<!-- -->`. flashtrace finds it in exactly this form only.
- Samples of IDs belong into the markup, outside of comments, or into `.txt` files, so that they are no items. Write no `/*` in a string between the
  `---`, such as the pattern of `import.meta.glob`: flashtrace takes what follows for a comment, and samples in the markup become items.
- `src/content/trace.txt` is output of specknit. `tests/site.rs` fails when specknit prints something else.
- `src/content/states/` has the states of the demo, each with its files and its output. `tests/site.rs` writes the files, runs specknit and
  compares.
- The headline, the sentence below it and the category are in `src/content/hero.ts`. The READMEs, `Cargo.toml` and `npm/build.mjs` have the same
  ones, which `tests/site.rs` checks. The description and the social preview of the repository are settings of GitHub: change them, too.
- The pages of the documentation are made by Starlight. `src/content.config.ts` loads them, and `src/docs/` has what is special about them.
- Check the comparison with Spec Kit now and then, and update its date in `src/components/Comparison.astro`.

## Add a test runner

`specknit verify` knows test runners through adapters in `src/runners/`. The verdict, the age check, the command line and
the reports are shared and need no change. A new runner takes:

1. **An adapter** that implements `Runner` and `TestSources` from `src/runners/mod.rs`:
   - `TestSources::select` goes from the file and line of a tag to its tests, by name or by position. If only a run knows how
     many cases there are, the selection is `open`. If a tag cannot be linked, it returns `Unresolved::Here` with the reason. It
     never guesses. For a file of another language or workspace it returns `Unresolved::Elsewhere`.
   - `TestSources::declaration` returns the source of the same tests for the reviews of scenarios. Without it, they are
     unverifiable.
   - `Runner::read` turns a report into a `TestRun`: when the run started, and one case for each execution of a test. It
     refuses a report without a start, and one with a status it does not know. It never decides whether a requirement is
     verified.
   - Reuse `junit.rs` for JUnit XML. Another runner for JavaScript and TypeScript needs no adapter, only a reporter that writes
     the format in `schemas/`.
2. **An entry** in `RUNNERS` in the same file. `--runner` and `specknit.toml` accept its name from then on. Add it to the
   help text in `src/cli/args.rs` and to the table in `docs/verification/test-results.md`.
3. **Tests**: describe the runner with an `Example` from `tests/common/adapter.rs` and call `check`, as in
   `tests/runners.rs`. Add reports of real runs to `tests/fixtures/runners/`.

## Rules for main

`.github/rulesets/main.json` is the ruleset of `main`. Changes arrive by pull request, all checks have to pass, and
force pushes and deletion are refused. GitHub does not read the file by itself. After a change, or when a job gets a new
name, a maintainer applies it:

```sh
# the first time
gh api repos/Mkots/specknit/rulesets --method POST --input .github/rulesets/main.json
# later, with the ID from `gh api repos/Mkots/specknit/rulesets`
gh api repos/Mkots/specknit/rulesets/ID --method PUT --input .github/rulesets/main.json
```

**Urgent fixes** also go through a pull request. If a check fails for a reason that has nothing to do with the fix, such
as an outage or a new advisory, an administrator can merge with "Merge without waiting for requirements to be met". Say
why in the pull request, and repair the check next. Nobody can push to `main` directly, administrators included.

## Dependencies

Dependabot proposes updates of crates, GitHub Actions and the tools of `packages/` and `site/` every week. Actions stay pinned to a full commit SHA with the
version in a comment. These versions are raised by hand:

- `flashtrace` in `Cargo.toml` and `mise.toml`, together with the conformance fixtures, see
  `tests/fixtures/conformance/README.md`
- the crates of oxc in `Cargo.toml`, all to the same version, because most of its releases break something. What a new one reads
  differently can make recorded reviews stale, see [ADR-0003](.specify/memory/adr/0003-read-javascript-and-typescript-with-oxc.md)
- the evidence in `tests/fixtures/evidence/`, if nextest or `llvm-cov` changes its format, see the README there
- the tools in `mise.toml`. Run `mise lock` afterwards, which updates the checksums in `mise.lock`
- mise itself: `min_version` in `mise.toml`, and `version` of `mise-action` in the workflows
- the image in `scripts/package-gnu.sh`
- npm in `npm/bootstrap.sh`
- Vitest and Playwright in `tests/fixtures/runners/package.json`, together with the reports next to it, see the README there
- the lowest supported versions of both, in the `peerDependencies` of `packages/`, in `scripts/tasks/reporters-packed.sh` and in
  the documentation

Container images come from `ghcr.io` where their publisher offers them there, because other registries limit anonymous
downloads and CI has no login. Each image is pinned by the digest of its index. An exception states its reason in a comment
next to the image.

The minimum Rust version is `rust-version` in `Cargo.toml`. Raising it is a minor release and is also noted in
`docs/getting-started/installation.md`. `mise.toml` has a patch release of the same version, and `mise run lint` fails if the two differ. The published
executables are built with it.

## Versions

Releases follow [Semantic Versioning](https://semver.org). The interface is what a script can rely on: commands, options,
exit codes, JSON output, and the files in `.specify/`. Before 1.0, a minor version may break it, and a patch version does
not. The Rust library is internal and has no stable interface: only `src/lib.rs` says what can be used from outside.

## Release

1. Raise `version` in `Cargo.toml` and in `packages/*/package.json`, and the version in `docs/getting-started/installation.md`.
   `mise run lint` compares them. Run `cargo build` to update `Cargo.lock` and `cargo run -- init` to update the installed copies.
   If users have to look at something, write a guide in `docs/migrations/`. Merge this as a pull request.
2. Optional dry run: start the [Release workflow](https://github.com/Mkots/specknit/actions/workflows/release.yml) by
   hand on `main`. It builds, packages and tests everything for Linux and publishes nothing. The archives are attached to the
   run. The `package` jobs on `main` do the same if a change can affect the executables. With the
   option for macOS, it also runs `lint` and the tests there and builds the binaries for it. Do so before the tag, because the release
   stops if they fail. To try the packages from npm, release a version such as `0.2.0-rc.1`.
3. Tag the merged commit and push the tag:

   ```sh
   git switch main && git pull
   git tag v0.9.0 && git push origin v0.9.0
   ```

   Do not create the release on the website of GitHub: the workflow does that, and fails if there is one.

   The workflow checks that the tag fits `Cargo.toml` and is on `main`, repeats all checks of CI, tests on macOS and builds for it,
   and publishes the archives with checksums, release notes and provenance attestations. Then it publishes the reporters, their SDK
   and the same executables to npm at the same time. `specknit` follows when npm has all that it needs. A version such as
   `0.2.0-rc.1` becomes a pre-release, and gets the tag `next` on npm instead of `latest`.
4. In `examples/turborepo/`, raise the reporters in the `package.json` files and specknit in `.github/workflows/verify.yml`, and run
   `pnpm install` to update the lock file.
5. Verify the release: follow the [installation](docs/getting-started/installation.md), including the checksum and `gh attestation verify`. Edit the
   release notes if the generated list does not explain a breaking change.

If the workflow fails before it publishes, fix the cause on `main`, delete the tag and set it again. Never move the tag of
a published release; publish a new patch version instead.

If only `publish to npm` fails, run the failed job again. It skips what npm already has.

Only the job `publish` can write to the repository, and only `publish to npm` can publish there. They check out no code
and build nothing. Jobs that run code of a pull request have a read-only token and no secrets.

### Set up npm

This is needed once, shortly before the first release, because npm drops a trusted publisher that is not used within two
days. There is no npm token in GitHub: npm trusts the workflow `release.yml` in the environment `npm`.

1. Use the npm account `mkots`, which owns the scope `@mkots`. It needs two-factor authentication.
2. Allow the environment only for tags of releases:

   ```sh
   gh api repos/Mkots/specknit/environments/npm --method PUT \
     -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'
   gh api repos/Mkots/specknit/environments/npm/deployment-branch-policies --method POST -f name='v*' -f type=tag
   ```

3. Reserve the names with an empty version `0.0.0`, and register the workflow for them. For a new package
   later, name it before the tag, as in `npm/bootstrap.sh @mkots/specknit-reporter-sdk`.

   ```sh
   npm login
   npm/bootstrap.sh
   ```

4. After the first release, open the settings of each package, and under "Publishing access" choose "Require two-factor
   authentication and disallow tokens".

### Platforms of the npm package

`npm/targets.mjs` lists them, with the oldest glibc and macOS that they support. `npm/verify.mjs` fails when an
executable needs a newer one. In that case raise the version there, in `npm/launcher/` and in the installation page. For macOS it
is set in `scripts/package.sh`, and for glibc it follows from the image in `scripts/package-gnu.sh`.

## Measuring CI

Run `node scripts/ci/timings.mjs 52388410577 52401828003` with an authenticated GitHub CLI.
Group successful first attempts by workload and cache state. Check the restore logs for hits.
The script rejects different job sets. It measures seconds from the first job start through the
end of `ci`, separate initial queue time, aggregate cache step seconds and unrounded Linux
runner-minutes, including concurrent jobs. The p95 uses nearest rank. The API timestamps include
job setup and teardown, so they differ slightly from the log timestamps in #224.

| Baseline | n | Elapsed median / p95 (s) | Queue median / p95 (s) | Runner-minutes median / p95 |
|---|---:|---:|---:|---:|
| [Rust PR](https://github.com/Mkots/specknit/actions/runs/52387264849) [pair](https://github.com/Mkots/specknit/actions/runs/52389451694) | 2 | 411 / 441 | 6.5 / 7 | 9.80 / 10.23 |
| [Full main](https://github.com/Mkots/specknit/actions/runs/52388410577) [pair](https://github.com/Mkots/specknit/actions/runs/52401828003) | 2 | 737.5 / 804 | 5.5 / 6 | 36.93 / 39.17 |

Issue 258 removed the second run of the tests, and the job for the minimum Rust version. Both runs had all jobs and no cache. Single runs
differ a lot, so the minutes say more than the seconds:

| Pull request with all jobs | Elapsed (s) | Runner-minutes | Artifacts of the tests (MB) |
|---|---:|---:|---:|
| [Before](https://github.com/Mkots/specknit/actions/runs/53303617645) | 410 | 41.3 | 17.7 |
| [After](https://github.com/Mkots/specknit/actions/runs/53324769949) | 299 | 34.4 | 23.2 |

On the same commit, the evidence of five parts and that of one run without parts gave the same result for all 1,157 pairs of a test and a requirement.

Only main writes dependency and build caches. To diagnose a cold build, disable both cache steps
of the job. Never include all of `target` or `.specknit`. To repeat setup locally, run
`mise run reporters` and `mise run site` separately without `CHROMIUM_PATH`. For the example,
force the Chrome install by running the fallback command directly. For a fresh Flashtrace,
install it with mise and run `mise run dogfood` without the downloaded tools on PATH.

At night, two gates independently evaluate their Rust runs against the web results of the same commit and run.
The CI profile enforces fingerprints and rejects retries before the child hit can pass.
The independent gap fixture still exercises both thresholds.

For performance investigations run `mise run benchmark 20k`, `mise run benchmark 50k` and
`mise run benchmark .` after collecting results. On Linux use `/usr/bin/time -v` with
`target/debug/specknit --profile ci` followed by `trace`, `verify`, `gate` or
`verify --evidence target/specknit/evidence` to record wall time and peak RSS.
Investigate increases over 20% in either median across five runs with the same input and runner.

On pull requests `scripts/ci/selection.sh` logs the affected plan after dogfood for comparison.
It cannot skip a check. Shared or unknown inputs fall back to full evaluation. Lockfiles and
the Rust manifest select all jobs even in quick mode. Remove the selection step to stop the experiment.

Use **Compare nextest partitions** in Actions to compare one runner with two or three
hash partitions. Compare the slowest independent build with the full archive path, including
upload, download and scheduling. Sum all jobs used by each alternative to price the speedup.
The comparison uses the unpartitioned JUnit inventory as the reference for genuine skips,
failures and retry counts. It never supplies results to dogfood.

The job `test` runs on five machines, each with an instrumented build of its own, and is the only run of the
Rust tests in a pull request, on `main` and for a release. `scripts/ci/merge-partitions.py` joins the reports and the
[execution evidence](docs/verification/rust.md#execution-evidence) before `dogfood`. It refuses them if a part is
missing or repeated, if a test ran in no part or in two, or if the evidence does not have exactly the attempts of its report. To change the number, change the list `part`
in `ci.yml` and the number in the call of the script. `mise run test` still runs all tests.
The job `site` runs on two machines. The reporter supports shards, so `specknit verify` itself notices a missing one.

Run **CI** manually on the same main commit after its push finishes to measure warm restores.
The separate partition experiment is manual too. Its checker has offline regression tests
in `python3 scripts/ci/test-partitions.py`. Use `BENCHMARK_BASE=origin/main mise run benchmark .`
to compare the two gate scopes with one snapshot against the standalone CLI commands.

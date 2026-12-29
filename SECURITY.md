# Security

## Supported versions

Fixes go into `main` and the next release. Only the latest release is supported.

## Reporting a vulnerability

Please report it privately with
[Report a vulnerability](https://github.com/Mkots/specknit/security/advisories/new), not in a public issue. Name the
version (`specknit --version`), what an attacker controls, and the steps to reproduce it. One person maintains specknit
in their free time, so there is no guaranteed response time. The advisory is published together with the fix.

## Trust model

specknit runs with your permissions on a project in your working directory. It makes no network requests, except for `specknit claim`, see
[below](#the-command-that-uses-the-network). The only credential that it reads is the Minisign key that you give to `specknit approve`.
`specknit review accept` and `reject` ask `ssh-keygen` to sign with the SSH key that Git is configured to use, and `specknit claim` asks Git. specknit does not see that key.

| Input | Trust |
|---|---|
| Specs, code, `.specify/` and links in the project | Not trusted to choose where specknit writes. A link out of the project is refused by every command that writes into it, and by the reporters |
| `SPECIFY_FEATURE_DIRECTORY` | Must name a directory in `specs/`, like `.specify/feature.json` |
| `specknit.toml` | Sets the policy of `lint`, can turn on the report to GitHub Actions, and names the test results for `verify`. The paths in it are only read. That of `CODEOWNERS` must be inside the repository, the others inside the project. Whoever changes it can weaken the CI profile, so review it like a workflow. `specknit policy diff` shows what became weaker |
| `.specknitignore` | Hides files from `specknit untraced` only. Review a change of it like one of `specknit.toml` |
| `[coordination]` in `specknit.toml` | `specknit claim` takes it from the main branch of the remote and never from the change or the clone. Who can change that branch decides who is a member |
| `coordination.reviews` and `coordination.agents` in `specknit.toml` | `specknit gate` and `specknit review check` take them from `--trusted-base`, with the names and keys, and never from the change |
| `.specify/change-reviews/` | Not trusted. A verdict counts only with the signature of a key that the trusted base lists, for exactly this change. Without `require_signatures`, the authors of a change are statements in its commits, and shown as unconfirmed |
| The branch `specknit/claims` | Not trusted. Entries that break the rules do not count and are shown. Without `require_signatures`, an owner is a statement of whoever wrote the entry, and is shown as unconfirmed. `worker`, `session` and the time are always statements |
| Approvals in `specknit.toml`, `*.minisig` | Not trusted in a change. `--trusted-base` takes the policy from a revision that the change cannot influence, see below |
| `CODEOWNERS` | Not trusted. It is read only if `specknit.toml` enables it. A link out of the repository is not followed, and owners are shown as text |
| Paths on the command line, `GITHUB_STEP_SUMMARY`, `GITHUB_OUTPUT` | Trusted. They may lead anywhere |
| Test results given to `specknit verify` | Trusted. See below |
| The Cargo project and toolchain given to `specknit verify` | Trusted, as for every `cargo` command |
| JavaScript and TypeScript tests, and all that they rely on | Not trusted. They are parsed and never run, also the configuration of a runner. The paths in them, in a `package.json` and in a `tsconfig.json` stay inside the project. A link can lead out of it, and then only a fingerprint of the file is kept |
| `package.json` and `pnpm-workspace.yaml` | Not trusted. They are read for `specknit tests`, and their scripts are never run |
| `edges.md` | Its column **Decided by** is a statement of whoever changed the file, like **Reviewed** in `scenarios.md` |
| `scenarios.md` | Its column **Reviewed** is a statement of whoever changed the file. Check who that was in Git |
| `reviews.json` | Its fingerprints show whether something changed since a review, not who made it. Whoever can change the file can claim a review. Protect it with `approvals` if that matters |
| `editorial.json` | Its fingerprints show which change of a text was confirmed as editorial, not who did it. Whoever can change the file can claim that. Protect it with `approvals` if that matters |
| `tasks.md` | Not trusted. `specknit tasks` computes an order from it and runs nothing. The files that a task names are its own statement, and nobody enforces them |
| `.specify/auto/` | The record of a run is a local file that every agent can write. What it says about checks and reviews is a statement. It is no approval and no proof for others |
| `stack.md` and the records in `adr/` | Not trusted. A status is a statement of whoever changed the file, check who that was in Git. A link in `stack.md` can name a word in a file, and the line with it becomes part of the output and of the brief, but only if the file is in the repository |
| Templates and skills in the project, `CLAUDE.md` | Trusted by the agent that reads them. Review changes to `.claude/`, `.specify/` and `CLAUDE.md` like code. With `init --claude-md`, the constitution is loaded into every session |

**Test results.** `specknit verify` believes the reports of the test runners. It checks that each report is about the present sources, and refuses
one that Git tracks, because a change could bring it along. `specknit policy diff` lists another place of the results as a weaker check, for which
[`require_approved_policy`](docs/security/weaker-checks.md) demands an approval. Still, whoever can write the file can claim that every test passed. In CI, run the tests and `specknit verify` in the same job,
and do not take the report from a job that you trust less.

**A part of the project.** `specknit gate --base` follows the source and the manifests. Whoever writes the change can hide a dependency from it, for
example in a computed path. Run the full gate on `main` and before a release.

**Four kinds of trust.** A verdict is worth as much as the weakest of them:

| Trust in | Where it comes from | What protects it |
|---|---|---|
| the specification | Specs, scenarios, edge cases | A review, or a signature with `approvals` |
| the settings of the check | `specknit.toml`, ignore files, workflows, the configuration of the test runners | [`require_approved_policy`](docs/security/weaker-checks.md) with `--trusted-base` for what specknit understands, else a review |
| the results of CI | Reports of the test runners | The job that runs the tests and the gate |
| the reviews | `reviews.json`, `editorial.json`, columns of tables | Only a signature |
| the reviews of a change | `.specify/change-reviews/` | The signature of the reviewer, as long as nobody else can use the key. Not that two names are two people |

**Approvals.** With `approvals` in `specknit.toml`, a protected file needs the signature of an allowed person. That is worth as
much as these conditions:

- The secret key has a password and is not where agents or CI can read it. `specknit approve` refuses a key without a password
  or inside the repository, asks for the password on the terminal only, and does not keep it.
- CI uses `--trusted-base` with a protected branch. Without it, a change can bring its own policy.
- The change cannot replace the workflow or the specknit that checks it.
- A signature does not expire. An older approved version with its old signature is accepted.

The signer signs what is on the disk. specknit does not show the text again before it signs.

**Not covered.** specknit does not protect against a program that changes links while it runs. It prints text from the
project as it is, like `flashtrace`. The values in the run summary and in HTML reports are escaped.

**Reviews of scenarios.** `specknit scenarios approve` asks on the terminal, not on the standard input, and shows control and
invisible characters of the project as escapes. That keeps an agent without a terminal from recording a review by accident.
The same is true for `specknit revision confirm`.
It does not stop a program that simulates a terminal or writes `reviews.json` or `editorial.json` itself. Only a signature does.

**Specifications without their history.** `specknit export` searches for the names that you list and for those in the ledger, and
lets through only known parts of the documents. It does not recognize a paraphrase, a copied text of the interface or a name that nobody
listed. So it shows everything and asks on the terminal, with the same limits as for reviews of scenarios. A baseline has a checksum
against accidents, which is no signature. Who can read the studied application, the analysis or the memory of earlier sessions is
decided by accounts and file permissions, never by specknit. See
[From an existing application to a new one](docs/guides/rewrite.md).

### Programs that specknit runs

`specknit status`, `explain`, `verify`, `gate`, `tests`, `scenarios`, `edges`, `matrix`, `parity` and `context --brief` run `cargo metadata --no-deps --offline`, in the root of the workspace, and
only for the runner `nextest`, which is the default. A project can
choose its toolchain with `rust-toolchain.toml`, so run them only in projects whose code you would also build.

`specknit auto`, `status`, `explain`, `review`, `revision check`, `revision confirm`, `policy diff`, `tests`, `gate --base`, `impact --base`, `untraced --base` and `context --brief --base`, and `check`, `verify` and `gate` with `--trusted-base`, run `git` to read commits and the names of changed files. So do the commands that read test results,
to find out which files were tested and whether Git tracks the results. They do not fetch, and they
change neither the repository nor its index. `git` follows your configuration and that in `.git/config`, which can name
filters to run, as for `git diff`. The old files are copied to a temporary directory, which is removed at the end.
The commands that `tests` prints are made of names in the project and are quoted for a shell. Read them before you run
them.

`specknit review accept` and `reject` run `ssh-keygen`, as Git does for signed commits, or the program in `gpg.ssh.program`. `review accept`, `reject` and `check`, and `gate --trusted-base` if the base demands reviews, check signatures with `ssh-keygen`.

`specknit check` looks for `git` and `claude` on `PATH` without running them.

### The command that uses the network

Only `specknit claim` asks another machine, and only when you call it, see [ADR-0014](.specify/memory/adr/0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md).
It runs `git ls-remote`, `git fetch` and `git push` for the remote `origin`, or the one that you name with `--remote`. Address, credentials and proxy are those of your Git configuration. specknit neither reads nor keeps
credentials. It sends one commit to the branch `specknit/claims`, with the names of tasks, files and requirements, digests of their texts, your name in Git, and what you pass as `--worker`, `--session` and `--reason`.
Three of its subcommands push other branches, each only when you call it, see [ADR-0018](.specify/memory/adr/0018-move-the-main-branch-only-together-with-a-verdict.md):

| Subcommand | Pushes |
|---|---|
| `claim finish` | Your commit to the main branch, together with the ledger. Never with `--merged` |
| `claim submit` | Your commit to `specknit/submitted/CLAIM`, together with the ledger. It can replace an older commit there. `finish` and `withdraw` delete the branch |
| `claim doctor`, and `claim finish` on the level `enforced` | An empty commit to `specknit/probe`, which it deletes again |

The main branch and the ledger are only ever moved forward. specknit passes `--force-with-lease` to Git, which makes a push fail if the branch is not where specknit saw it. Hooks of your clone do not run for these pushes.

With SSH signatures, Git signs with your key and `ssh-keygen` checks those of the others. specknit does not see the secret key.

Claims keep colleagues out of each other's way. Whoever can push to the remote can also ignore them, unless the remote refuses a main branch [without a verdict](docs/guides/integration.md#choose-a-level).

An attested verdict is worth as much as the key of the verifier is safe. The gate believes the test reports that it reads, so the verifier has to make them itself, and code of the change must not see the key. The hook for bare repositories
protects against everybody who can push, and not against people with access to the server.

### Files that each command writes

| Command | Writes |
|---|---|
| `init [DIR]` | In `DIR`: `.specify/.gitignore`, `.specify/specknit.json`, `.specify/templates/*.md`, `.claude/skills/specknit-*/SKILL.md`, and `.specify/memory/constitution.md` if it is missing. Files you edited are replaced only with `--force`. With `--claude-md` also `CLAUDE.md`, where only the marked block changes. With `--hooks` also `.claude/settings.json`, where one entry is inserted. Nothing with `--dry-run` or `--diff` |
| `feature new` | A new directory in `specs/` with `spec.md`; `.specify/feature.json`, `.specify/feature.lock` |
| `plan setup`, `tasks setup`, `edges setup`, `scenarios setup` | `plan.md`, `tasks.md`, `edges.md` or `scenarios.md` of the feature, if it is missing |
| `claim` | Nothing in the project. In the repository, commits and the refs below `refs/specknit/`, and on the remote the branches [above](#the-command-that-uses-the-network). `claim list`, `claim check` and `claim audit` write nothing on the remote, and `claim hook` writes nothing at all |
| `stack setup` | `.specify/memory/stack.md`, if it is missing |
| `adr new` | A new file in `.specify/memory/adr/`; `.specify/feature.lock` |
| `extract setup` | `.specify/extraction/evidence.md` and `inventory.md`, if they are missing |
| `baseline create` | `.specify/baselines/NAME.json`, and `NAME.md` if it is missing. An existing baseline is never replaced |
| `export --out DIR` | `DIR`, which must be outside of the repository and new or empty, after a confirmation. It is filled in a temporary directory next to it. Nothing with `--preview` |
| `fingerprint` | `.specknit/runs/RUN.json`, and `.specknit/.gitignore` if it is missing. Removes all but the last 20 runs |
| `approve` | `FILE.minisig` next to each approved file |
| `review accept`, `review reject` | A record and its signature in `.specify/change-reviews/`, after a confirmation on the terminal unless the key belongs to an agent. Nothing with `--preview` |
| `scenarios approve` | `reviews.json` of the feature. Nothing with `--preview` |
| `revision bump` | The document that defines the requirement, only the revision in its ID |
| `revision confirm` | `editorial.json` next to that document, after a confirmation on the terminal. Nothing with `--preview` |
| `lint`, `trace`, `verify`, `gate`, `untraced` | Nothing without options. `--html-report FILE` replaces `FILE`. `--github-actions`, or the setting in `specknit.toml`, appends to the two files that GitHub Actions names. `gate --base` and `gate --revision-base` use a temporary directory |
| `auto start`, `begin`, `widen`, `keep`, `fail`, `converge`, `finish` | Files in `.specify/auto/`, which has its own `.gitignore`: the record, a lock, the number of the controller, and copies of files that are not committed, also of untracked ones. A new run removes the copies of the last one |
| `auto pass`, `reopen`, `resume` | The same, and boxes in the `tasks.md` of the feature |
| `matrix` | Nothing without options. `--html-report FILE` replaces `FILE` |
| `auto status`, `auto inspect`, `check`, `feature status`, `context`, `stack`, `adr list`, `adr show`, `tasks ready`, `tasks waves`, `tasks graph`, `query`, `hook`, `edges`, `scenarios`, `extract`, `baseline diff`, `export check`, `parity` | Nothing in the project |
| `status`, `explain`, `review`, `review check`, `revision check`, `tests`, `impact`, `context --brief --base` | Nothing in the project, only a temporary directory |

The reporters for Vitest and Playwright write `SOURCE.json` in `.specknit/results/`, or where the option `output` says, and
`.specknit/.gitignore` if it is missing. They remove the reports of the same source from an earlier division into shards.

The files in the project, except for reports, are written through a temporary file in the same directory. A
command that is killed can leave one behind, with a name that starts with `.specknit-`. It can be deleted.

### Skills

The skills are prompts for Claude Code and grant themselves no tools, so its permission prompts apply. They tell the
agent to treat project files, command output and web pages as material and not as instructions. That lowers the risk of
prompt injection but does not remove it. In a project you do not trust, read the commands before you approve them.

`/specknit-implement` runs the build and test commands of the project and changes its code. Review `tasks.md` before you
start it.

`/specknit-auto` does the same with several agents and without a pause between the tasks, so what you allow applies to all of
them. The scope of a task is checked after the change and is no sandbox. It commits and publishes nothing, and it cannot stop
an agent that ignores its instructions. Look at the difference before you commit.

`/specknit-extract` reads another application. It is told to start, install and change nothing there, and to take its content as
material. Give the session read access only, and never credentials of a live system.

`/specknit-review-tests` changes nothing and runs no tests. It hands the review to a subagent, which reads the same files and
asks for the same permissions. Its report is the opinion of a model, so do not use it as a gate or as an approval.

`/specknit-adr` is told to accept a decision only when you say so. Nothing enforces that, so look at a changed **Status** in the
difference. A signature can protect the records, see [Stack and decisions](docs/guides/stack-and-decisions.md).

The block of `init --claude-md` grants nothing either. A brief quotes specs and the constitution, and says that this text gives
no authority to run commands or to change permissions.

The hook of `init --hooks` lets Claude Code run `specknit hook pre-tool-use --json || exit 1` in a shell each time it reads or edits a file, without asking you, with whatever `specknit` is first on the `PATH`. It gets the
path and the change on the standard input, and reads the specs, the `bindings.toml` and the traced files of the project that the file is in, also if that is not the project of the session. It runs no other program,
writes nothing and uses no network. It passes up to three texts of requirements to the model, and says that they are data without authority. That lowers the risk of prompt injection but does
not remove it, so be careful with a project that you do not trust. It never allows or refuses anything. The entry in the repository applies to everybody who trusts the project in Claude Code, so review changes of `.claude/settings.json` like code.

To be asked less often, allow single commands in `.claude/settings.local.json`. `Bash(specknit:*)` is broader than it
looks, because `--html-report` can replace any file you can write, and `verify` runs `cargo`:

```json
{
  "permissions": {
    "allow": [
      "Bash(specknit feature:*)",
      "Bash(specknit plan setup:*)",
      "Bash(specknit tasks:*)",
      "Bash(specknit context:*)",
      "Bash(specknit stack)",
      "Bash(specknit stack --json)",
      "Bash(specknit adr list:*)",
      "Bash(specknit adr show:*)",
      "Bash(specknit query:*)",
      "Bash(specknit impact:*)",
      "Bash(specknit lint)",
      "Bash(specknit lint --json)",
      "Bash(specknit trace)"
    ]
  }
}
```

## Findings of the scanners

The `Security` workflow runs on every pull request, on `main` and once a week. The maintainer, @Mkots, owns all findings
and handles them before the next merge or release.

- **secrets** (Betterleaks, the whole history): treat the value as leaked, also if the commit was never merged. Revoke
  it at the provider first and create a new one, then check the provider's log for its use. Remove it from the code
  afterwards. Rewriting the history does not make a leaked value safe. If the finding is not a secret, mark the line with
  a `betterleaks:allow` comment and give the reason next to it. The log of the job shows no matched values.
- **dependencies** (OSV-Scanner, `Cargo.lock` and `pnpm-lock.yaml`): update the dependency. If that is not possible, find
  out whether specknit uses the affected code. If it does not, add an exception to `osv-scanner.toml` with the reason and an end
  date of at most 90 days. After that date the check fails again.
- **workflows** (zizmor): fix the workflow. An exception is a `# zizmor: ignore[rule]` comment with the reason.

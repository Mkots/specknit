# Workflow in Claude Code

In a Git repository, set the project up and see whether everything is in place:

```sh
specknit init
specknit check
claude
```

*Since 0.4.0.* `specknit init --minimal` installs only what steps 2, 4 and 6 need, see [Modes](modes.md).

Then, in Claude Code:

1. `/specknit-constitution` sets the project's principles (optional).
2. `/specknit-specify <what you want to build>` writes the spec. Each requirement gets an ID.
3. `/specknit-edges` looks for [edge cases](../guides/edge-cases.md) that the requirements leave undecided, `/specknit-clarify` resolves
   open questions, and `/specknit-checklist <area>` tests how well the requirements are written (all optional).
4. `/specknit-plan` and `/specknit-tasks` write the plan and the task list.
5. `/specknit-analyze` checks the documents against each other (optional).
6. `/specknit-implement` writes code and tests and tags them with the requirement IDs.
7. `/specknit-review-tests` asks an independent reviewer whether the assertions check what the requirements promise
   (optional, see [Review of assertions](../verification/review-of-assertions.md)).
8. `/specknit-converge` compares the code with the documents and adds what is missing as new tasks. Repeat steps 6 to 8
   until it finds nothing.

`specknit feature status` shows the documents of the active feature and the next step.

## Other ways to start

To start from an application that exists, `/specknit-extract` describes what it does, see
[From an existing application to a new one](../guides/rewrite.md).

Before a plan, `/specknit-stack` and `/specknit-adr` can record what the project uses and why (optional, see
[Stack and decisions](../guides/stack-and-decisions.md)).

`/specknit-auto --feature <feature>` does steps 6 to 8 in one go, see [Implementation loop](../guides/implementation-loop.md).

If you do not know which feature a change belongs to, ask before step 2:

```text
/specknit-discover Add Google sign-in for existing accounts
/specknit-discover --path src/auth/
/specknit-discover --base origin/main
```

It compares the change with all specifications and recommends to reuse, revise or add a requirement, to split the work, or to
start a new feature. It cites the requirements, asks what would change the answer, and writes nothing. For files it uses
[`specknit untraced`](../guides/files-without-a-requirement.md) and tells links that exist from matches that it infers.

## What appears in the project

```text
.specify/
  memory/constitution.md    principles
  memory/stack.md           technologies (optional)
  memory/adr/               decisions (optional)
  templates/                templates of the documents
  specknit.json             the files that specknit installed
  feature.json              the active feature
.claude/skills/specknit-*/  skills for Claude Code
specs/001-<name>/
  spec.md  plan.md  tasks.md
  research.md  data-model.md  quickstart.md  scenarios.md  edges.md  reviews.json
  contracts/  checklists/
specknit.toml               shared settings (optional)
```

Claude Code asks before it runs `specknit`. [SECURITY.md](../../SECURITY.md#skills) lists the commands that are reasonable to
allow for a project, and what specknit trusts, runs and writes.

## See the trace work

`specknit trace` shows where you stand at any point. It exits `1` until the code and tests exist. To see how a changed
requirement is caught, raise the `#1` of one ID in the finished `spec.md` to `#2` and run `specknit trace` or
`flashtrace` again: both list the code and test written for the old revision.

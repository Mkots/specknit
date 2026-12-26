# Modes

A mode of `specknit init` says how much of specknit your project uses. Start with the smallest one that answers your question, and take
more when you need it.

*Since 0.4.0.*

| Command | You get | Your first result |
|---|---|---|
| `specknit init --minimal` | Requirements that are linked to code and tests | `specknit trace` |
| `specknit init --standard` | Also the results of the tests, and the outcomes that the tests have to show | `specknit gate` |
| `specknit init --strict` | Also edge cases and reviews by a person | `specknit gate` |
| `specknit init --existing` | A start for a project whose code was there before its requirements | `specknit adoption record` |

Without a mode, `specknit init` installs every skill and leaves the settings to you.

## Minimal

Which requirement has no code or no test, and which code was written for an older text of its requirement?

```sh
specknit init --minimal
claude
```

In Claude Code: `/specknit-specify <what you want to build>` → `/specknit-plan` → `/specknit-tasks` → `/specknit-implement`. Then ask:

```sh
specknit trace
```

All you need to know is how [requirements and tags](../concepts/requirements.md) look. `/specknit-clarify` asks you about unclear requirements, and
`/specknit-discover` finds the requirement that a change belongs to.

## Standard

Did the tests pass, and do they cover what a user can see? `--standard` adds the skills `/specknit-constitution`, `/specknit-analyze`,
`/specknit-converge` and `/specknit-checklist`, and sets the [policy](../verification/policies.md) `standard`. [`specknit gate`](../verification/gate.md)
then demands passed [test results](../verification/test-results.md) and a [scenario](../verification/scenarios.md) for each requirement, and in CI a
[new revision for each changed text](../guides/revisions.md).

## Strict

What happens at the limits, and did a person look at the tests? `--strict` installs all skills and sets the policy `strict`, which also demands
[edge cases](../guides/edge-cases.md) and [reviews](../verification/scenarios.md#reviews-of-scenarios).

## Existing

`--existing` has the skills of `--standard` and the policy `basic`. You record which files have no requirement yet, and from then on the gate demands one for
new and changed files only. [An existing project](../guides/existing-project.md) leads you to a required check in CI.

## Change the mode

Run `specknit init` with another mode. `--diff` shows before what it is going to do.

- It adds the skills that are missing, and deletes none. Those that the new mode does not have are named, so that you can delete them. They do
  not come back.
- It changes the policy in `specknit.toml` if that is still the one of the previous mode. A policy that you wrote stays, and `init` tells you which one the
  mode goes with. Everything else in the file stays as it is.
- Files that you edited, the constitution and your own skills stay, as in every [update](upgrading.md).

The mode is recorded in `.specify/specknit.json`. An update with `specknit init` keeps it.

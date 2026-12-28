# Implementation loop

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
- **Claims.** If you [claimed](claims.md) the tasks, tell the skill the IDs. It runs `specknit claim check` before each task and at the end, and
  stops if a claim is stale or was taken over. Only you decide about renewing it.
- **Your changes** from before the start stay. They are not part of the difference that is reviewed.
- **Interruptions.** What was accepted stays accepted, unless a requirement or a file of the task has changed since. Then it is
  named for another look. What was running begins again and does not count as a failure.
- **What it proves.** specknit computes the changes, the order, the limits and the final check. What `pass` says about tests and
  reviews is the statement of the controller. If no other agent could review, the report says that the review was not
  independent.

The record is in `.specify/auto/`, which Git ignores, with copies of uncommitted files. The loop needs a Git repository with
a commit. [tests/fixtures/auto](../../tests/fixtures/auto) has a small project for trying it, with a rejection, an interruption and a
gap.

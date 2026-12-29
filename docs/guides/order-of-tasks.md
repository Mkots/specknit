# Order of tasks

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

- its **prerequisites**, `(depends on T001, T002)` in its text, exactly in this form. A task of another feature has the ID
  group of that feature in front: `(depends on login/T001, T002)`
- the **earlier phases**. Phases of different user stories do not wait for each other
- in its phase, a task without `[P]` for **all tasks before it**, and a task with `[P]` for those up to the last one without

Of the tasks that need nothing more, those with `[P]` run together if each names its files and they share none. A directory
shares all files in it. If two are in conflict, the first in the document goes first. A task without `[P]`, or without a
file, runs alone. The files are those that the text names. That is a planning aid, and no lock.

- `specknit tasks ready` looks at the boxes that are checked now. Ask again after each task.
- `specknit tasks waves` previews all groups, as if every task succeeds.
- `specknit tasks graph` shows each task with what it needs. `--mermaid` prints a diagram: solid arrows are
  prerequisites, dotted ones the order of the document, and lines with crosses are shared files.

## All features together

*New in 0.8.0.*

`specknit tasks ready --all` and `specknit tasks waves --all` plan the tasks of all features in `specs/`. Each task has the
ID group of its feature in front, as in a prerequisite: `login/T001`.

- A feature waits for another one **only where a task names a task of it**. Phases and a missing `[P]` say nothing about other
  features, so a task without `[P]` runs next to those of others.
- Two tasks that name **the same file**, or a file in a directory of the other, never run together. The feature whose
  directory comes first goes first.
- A task that names **no file**, or has a prerequisite in words, runs alone. While it is ready, nothing else is, so name the files.

If somebody [claimed](claims.md) tasks, `ready --all` leaves these out, lists them with what became stale, and lets others wait that are in conflict with them. It asks no remote and uses what your last `specknit claim` has seen.
In the JSON, that is `last_seen`. A task whose work was [integrated](integration.md) is done in every plan, also with an empty box. If your remote is not `origin`, name it with `--remote`.

A feature with a broken plan is left out, and so is one without a `tasks.md`. Both are listed under "Not in this plan". The others are
planned as usual, but the exit code is `1` if a plan is broken. A cycle breaks all features that it goes through. In the JSON,
`features` has each feature with `planned`, `ok` and the number of its `open` tasks.

The commands for a single feature know these prerequisites too. In its waves, a task that needs an open one of another feature is
listed apart, because nobody can tell when that will be done. [`/specknit-auto`](implementation-loop.md) works on one feature, and
stops with the name of the task when only such tasks are left.

## Exit codes and problems

The exit code is `0` for a valid plan, also if nothing is left to do, and `2` if there is no `tasks.md`, with `--all` in any feature. It is `1` for a
broken plan: IDs that are used twice, prerequisites that do not exist or cannot be read, cycles, a prerequisite against the
order, a list without tasks, or samples left from the template. Then there are no ready tasks and no waves, `ok` is `false`
in the JSON, and `problems` has the lines and the way around a cycle. Points in `review` do not change the exit code: a
task that is done before one that it needs, a reference to an old or unknown requirement, a prerequisite in words, and a checkbox
without a task ID.

**Older task lists** work without a change, and mean what they say: without `[P]`, one task after the other. To let more
run together, add `[P]` and the files, and name prerequisites that the order does not show. Two older forms are refused as
unreadable: replace a range such as `(depends on T001-T003)` by the list, and put a "depends on T001" in the middle of a
sentence into parentheses. `specknit init` updates the template and the skills.

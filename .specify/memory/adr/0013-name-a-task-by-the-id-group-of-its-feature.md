# ADR-0013 — Name a task by the ID group of its feature

**Status** Proposed

**Date** 2026-12-28

**Scope** Tasks in `tasks.md`, and everything that refers to one from outside of its feature

**Supersedes** None

## Context

Task IDs such as `T001` begin again in each feature. A plan of all features, a prerequisite in another feature and a claim on a task need a
name that is unique in the project and stays the same on every machine. People write it by hand, and a ledger will store it.

Each feature has an ID group already, taken from its directory without the number. The requirements use it, and `specknit lint`
reports two features that share one.

## Decision

A task is named `<ID group>/<task ID>` outside of its feature, such as `login/T001`. Inside, `T001` stays enough.

Tasks of several features go into the order that `specknit tasks` computes for one feature. There is no second graph with rules of its own.

## Alternatives

- **The name of the directory**, `001-login/T001`. It is unique for certain, but the number changes when two branches create a feature at the
  same time, and it differs from the names of the requirements.
- **IDs of flashtrace for tasks**, `task:login/t001#1`. Each task would become an item of the trace, which has to be covered.
- **Task IDs that are unique in the project.** All existing lists would have to change, and two branches would take the same number.
- **A graph of its own for all features.** Its answers could differ from those for one feature.

## Consequences

- Whoever renames the directory of a feature also renames its tasks. Prerequisites that lead nowhere are reported.
- A list with such a name is a broken plan for specknit 0.7 and older.
- Look at this again if a feature should ever have several task lists.

## Related requirements

The form is `req:project-plan/fr-001` and the order is `req:project-plan/fr-002`, in [specs/058-project-plan](../../../specs/058-project-plan/spec.md).

## References

- [Issue 202](https://github.com/Mkots/specknit/issues/202), which agreed on the form and on a single graph
- [Issue 203](https://github.com/Mkots/specknit/issues/203)

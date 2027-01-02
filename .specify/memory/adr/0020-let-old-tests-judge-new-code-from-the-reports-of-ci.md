# ADR-0020 — Let old tests judge new code from the reports of CI

**Status** Accepted

**Date** 2027-01-02

**Scope** `specknit replay`, and what it expects of the jobs that run tests

**Supersedes** None

## Context

[ADR-0016](0016-show-joint-changes-as-a-question.md) names tests that changed together with their code, and cannot say whether the behaviour changed. The old test on the new code can. specknit starts no tests, so somebody else
has to run them, and the answer depends on which files were there ([issue 222](https://github.com/Mkots/specknit/issues/222)).

## Decision

- **specknit plans and evaluates, and CI runs.** The plan has two commits and a list of files to bring back from the base. How to start the tests stays with the project.
- **The reports are those of the reporters, unchanged, in a directory for each combination.** Their fingerprint has the commit and the IDs of all files that differ from it. So it says already which version of a
  helper was used, and a run with other files than the plan names is refused.
- **The evaluation makes the plan again**, and trusts no plan that came with the reports.
- **The answer is information.** Neither the exit code nor the gate depends on it.
- **A pair that no run can answer is inconclusive in the plan**, such as a test that imports a name which is gone.

## Alternatives

- **A format of its own for the three results.** It would repeat what the reports say, and somebody would have to write it correctly.
- **The signals of issue 201.** They were given up for tests that use the existing reporters.
- **Let specknit make the checkouts and start the tests.** It would need to know how each project installs and builds, and it would execute code of the change.
- **A part of `execution` in `specknit tests --json`.** Its units are for one checkout and for everything that a change can affect. The plan here needs fewer tests, in three checkouts. Both can be used together.
- **Another exit code if something needs attention.** Nobody knows yet how many of these are false alarms.

## Consequences

- Up to two more runs for a change with such pairs. Reports that exist already can stand for both controls.
- Only Vitest for now. Another runner needs a reporter with a fingerprint, and its tests need positions.
- A file that only the test is known to use is brought back, although it can be code without a tag.
- Look at this again when there is experience with false alarms: a rule of the policy could demand an answer.

## Related requirements

[specs/065-replay](../../../specs/065-replay/spec.md)

## References

- [Issue 222](https://github.com/Mkots/specknit/issues/222), with the table of results

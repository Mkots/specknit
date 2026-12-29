# ADR-0016 — Show joint changes as a question

**Status** Accepted

**Date** 2026-12-29

**Scope** What `specknit impact` and `specknit gate` say about tests that changed together with their code

**Supersedes** None

## Context

An agent can break the code and change the test to match. All tests pass, and all links fit. A recorded review becomes stale then, but a project without reviews gets no hint. The source does not say whether a changed
expectation is a repair or a concealment ([issue 219](https://github.com/Mkots/specknit/issues/219)).

## Decision

- **specknit names each pair of requirement and test whose code and test changed while the text stayed the same.** It is information and changes no verdict.
- **A rule of the policy can demand a current review of these tests.** It is off in every level.
- **One computation serves both commands.** It uses the links of the trace and what reviews already know about the inputs of a test.
- **What cannot be told is reported as unknown.**

## Alternatives

- **Count assertions, and warn if there are fewer.** An inverted expectation has as many as before, and an assertion that moved to a helper would be reported without reason.
- **Fail the gate.** Most repairs change code and test together. People would switch it off or stop reading.
- **Let a model judge the assertions.** That is what `/specknit-review-tests` is for. The binary gives the same answer each time and works offline.
- **Ask for a new revision instead.** A repair does not change what the requirement says.

## Consequences

- With a base, `impact` and the gate read the base with all files that a test can rely on.
- Code that is used by the implementation and has neither a tag nor a binding is not seen.
- Projects that want certainty need recorded reviews, and approvals for `reviews.json`.
- Look at this again if a signed review (issue 207) can stand for the recorded one.

## Related requirements

[specs/061-joint-change](../../../specs/061-joint-change/spec.md), and the rule in `req:policy/fr-001`.

## References

- [Issue 219](https://github.com/Mkots/specknit/issues/219), with the experiment

# ADR-0015 — Hold changes against claims with the rules of the remote

**Status** Proposed

**Date** 2026-12-28

**Scope** `specknit claim check`, `renew` and `widen`

**Supersedes** None

## Context

A claim says who works on a task ([ADR-0014](0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md)). It does not say whether the work still fits the requirements, or whether the change stays in the files of the task. Both have to be answered on the computer of the
developer and in CI, and a change must not be able to influence the answer.

## Decision

- **A claim is stale if its own digests differ** from what the main branch of the remote has now. Changed settings are shown and do not count.
- **The owner accepts new inputs with an entry in the ledger**, `renew`, which keeps the ID and the generation.
- **A file outside of the claim is refused.** The owner can add it with a reason, `widen`, if nobody else has it. Specifications and settings are never added.
- **The change brings no rules.** Main branch, settings, members and ledger come from the remote. `--base` names its main branch and no commit of the clone.
- **In CI, the owner is who signed or made the commits**, and not a name that the workflow passes.

## Alternatives

- **Make a claim stale after each new commit on the main branch.** It is simple and always right, but then every claim is stale all the time, and people renew without reading.
- **Count changed settings as well.** Then one new setting stops everybody, although the verdict uses the current ones anyway.
- **Accept files that no other claim has.** Two agents would then change the same file, each believing that it is free.
- **Add missing files on their own.** The list of files would mean nothing, and nobody would see why a task grew.
- **Ask the remote in `specknit tasks ready --all`.** The answer would be newer, but the plan promises to work without a network. It shows what the last `specknit claim` has seen.

## Consequences

- Without claims, nothing changes.
- specknit reports a stale claim and cannot stop anybody. The skills ask before each step. The integration (issue 206) will refuse a stale claim.
- A change without a task, such as a new specification, fails the check. CI runs it only for changes that carry out tasks.
- A merge commit is not attributed to anybody. What it changes is still compared with the claims.
- Version 0.8.0 has to know the entries `renew` and `widen`, because a version that does not know a kind refuses the ledger.

## Related requirements

[specs/060-stale-claims](../../../specs/060-stale-claims/spec.md)

## References

- [Issue 202](https://github.com/Mkots/specknit/issues/202) with the agreed contract, and [issue 205](https://github.com/Mkots/specknit/issues/205)

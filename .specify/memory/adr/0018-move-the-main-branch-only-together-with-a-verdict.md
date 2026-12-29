# ADR-0018 — Move the main branch only together with a verdict

**Status** Accepted

**Date** 2026-12-29

**Scope** `specknit claim submit`, `finish`, `doctor`, `audit` and `hook`

**Supersedes** None

## Context

A claim can be taken over between the check of a change and its push, and the push still arrives ([ADR-0015](0015-hold-changes-against-claims-with-the-rules-of-the-remote.md)). An agent that writes "the gate passed" proves only that it wrote so. The teams that asked for this have no common forge, and some have only a bare repository.

## Decision

- **The main branch and the finish entry move in one atomic push**, each only from the commit that was seen. This extends [ADR-0014](0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md): `specknit claim` may push the main branch, `specknit/submitted/*` and `specknit/probe`.
- **The candidate is exactly the commit that the main branch gets**, and contains its tip. If the main branch moves, the work is merged or rebased and judged again.
- **The base judges.** Policy, level, members and verifiers are those of the commit that the work is based on. Everybody who reads the entry later uses the same, so a new key or level does not open finished tasks again.
- **An attested verdict has the signature of a verifier**, who is no member. `checked` and `enforced` demand one.
- **`enforced` has to be shown or stated.** specknit tries the hook with a branch for probes. Rights on a forge are a statement of the administrator, `enforced_by = "forge"`, which each answer repeats.
- **The hook has two parts.** `pre-receive` explains a refusal on every connection. `reference-transaction` looks while the branches are locked, and also stops programs on the server.
- **An entry is read before it is sent**, as everybody will read it. If it would not count, nothing moves.
- **Work without a task is integrated with a reason**, `--without-claim`, if nobody has a claim for its files.

## Alternatives

- **Only `pre-receive`.** It is the usual place, but it runs before Git locks the branches, and not at all for a merge on the server.
- **Only `reference-transaction`.** If it refuses, Git breaks the connection, and over HTTP nobody learns why.
- **Rebase in `finish`.** It would save a step, but the tests would have run on another commit than the one that arrives.
- **Judge entries with the current settings.** It is simpler to read, but a member who leaves would open all their tasks again.
- **Merge through the API of a forge.** The merge moves the main branch alone, each forge needs its own code, and a bare repository has none.
- **Let specknit run the tests.** The gate reads reports by design. Commands from a project would run where the key of the verifier is.

## Consequences

- Without `finish`, nothing changes. The level is `advisory` by default.
- After each integration, others have to merge or rebase before theirs. Many small tasks are integrated one after the other.
- A merge in a web interface reaches at most `checked`. `finish --merged` adds its verdict, and `audit` shows what has none.
- The gate believes the reports that it reads. The verifier has to run the tests, and the changed code must not see its key.
- Nobody can prove when an entry was written. An earlier entry of a member shows which settings the main branch had by then, so a higher level is safe from verdicts about older commits only from the next entry on.
- Everybody has to update first, because version 0.8 refuses a ledger with the new entries.
- Whoever administrates the server or the forge can go around all of it, and `audit` finds that.

## Related requirements

[specs/063-integration](../../../specs/063-integration/spec.md)

## References

- [Issue 202](https://github.com/Mkots/specknit/issues/202) with the agreed contract, and [issue 206](https://github.com/Mkots/specknit/issues/206)
- [Git hooks](https://git-scm.com/docs/githooks), `pre-receive` and `reference-transaction`

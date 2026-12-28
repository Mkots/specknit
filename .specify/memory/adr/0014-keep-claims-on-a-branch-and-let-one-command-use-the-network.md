# ADR-0014 — Keep claims on a branch, and let one command use the network

**Status** Proposed

**Date** 2026-12-28

**Scope** `specknit claim`

**Supersedes** None

## Context

Several developers and their agents work on one specification, on machines that share nothing but a Git remote. Something has to decide who gets a task. The remote can be GitHub, GitLab, Gitea or a bare
repository without a web interface.

Until now, `SECURITY.md` promised that specknit makes no network requests. The answer to "who has this task" is on the remote, so no command can give it without a request.

## Decision

The claims are on the ordinary branch `specknit/claims`. Each change is one commit with one entry, pushed without force. The remote accepts a push only on top of the last commit, so it decides who was first.

Only `specknit claim` uses the network, and only when somebody calls it. It runs `git ls-remote`, `git fetch` and `git push` with the configuration of the user, sends nothing but its entry, and keeps no credentials. All of that
is in `src/remote/`, which only `src/claim/` uses. The rules in `src/ledger/` know nothing about Git. `tests/claims.rs` checks both. No other command may get this right without a decision like this one.

## Alternatives

- **A coordinator server.** It needs accounts, a database and operation, and is a second product. It becomes necessary when workers must not have write access.
- **A ref of its own, such as `refs/specknit/claims`.** It works the same way, but Gitea can protect only branches from being replaced.
- **Issues or merge requests of a forge.** They differ for each forge, and a bare repository has none.
- **Only a script around specknit.** Then the rules for conflicts would exist twice, and every project would have to solve lost races and lost answers again.
- **An interface for several backends.** There is only one so far. The border between the rules and Git is enough to add it later.

## Consequences

- `SECURITY.md` names the exception.
- One branch is one queue. 64 separate writers need 20 seconds for one claim each. A controller that claims for all its agents avoids that.
- Whoever can push can write into the branch. Signatures show who it was, and a protected branch keeps the history.
- Everybody who uses a ledger needs a version of specknit that knows all kinds of its entries.

## Related requirements

[specs/059-claims](../../../specs/059-claims/spec.md), above all `req:claims/fr-001`, `req:claims/fr-002` and `req:claims/fr-010`.

## References

- [Issue 202](https://github.com/Mkots/specknit/issues/202) with the agreed contract, and [issue 204](https://github.com/Mkots/specknit/issues/204)
- [git push: the porcelain format](https://git-scm.com/docs/git-push#_output)

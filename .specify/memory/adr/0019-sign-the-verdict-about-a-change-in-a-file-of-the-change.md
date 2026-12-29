# ADR-0019 — Sign the verdict about a change in a file of the change

**Status** Accepted

**Date** 2026-12-29

**Scope** `specknit review accept`, `reject` and `check`, and `specknit gate`

**Supersedes** None

## Context

The gate has to be able to demand that somebody other than the author looked at a change ([issue 207](https://github.com/Mkots/specknit/issues/207)). That must work on any Git remote, without a server and a network request of the gate. specknit already has two kinds of signatures: Minisign for
[approvals](../../../docs/security/approvals.md) of single files, and SSH for claims ([ADR-0014](0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md)).

## Decision

- **People and keys are those of `[coordination]`**, with SSH keys. There is no third list. `coordination.agents` only marks which of the names belong to programs.
- **A verdict is a file with a signature beside it**, in `.specify/change-reviews/`, committed to the branch of the change. These files are no part of what is reviewed, so that adding one changes nothing.
- **The verdict lists what it is about**: the files with their content on both sides, the requirements behind them, and a digest of the settings of the trusted base. No commit is named, so a rebase or a merge of something unrelated leaves it valid, and a difference can be named.
- **Everybody with a part in the commits is an author**, also if somebody else committed last. In doubt, a person counts as an author.
- **All rules that fit a file count, and a rejection wins.** The rules come from the trusted base.

## Alternatives

- **Minisign, as for approvals.** It would need a second key for everybody who has claims, and an approval is about the lasting content of one file, not about a change. Approvals stay as they are: they ask for a password each time, which fits a document that seldom changes.
- **Sign a commit or a tag.** A commit names its parents, so each rebase would end the review. The signature of the last commit says who made it, not who looked at it.
- **Git notes, or the branch `specknit/claims`.** Both leave the change alone, but the gate would have to fetch them, and notes are not fetched by default. The verdict should travel with the change.
- **One digest in place of the lists.** The record would be shorter, and nobody could say why a verdict is outdated.
- **Bind only the files of a rule.** More reviews would survive, but a reviewer judges a change as a whole.
- **Two separate lists for people and AI.** Then a name could be in both.

## Consequences

- The record grows with the change. After the merge it stays as history, and can be deleted at any time.
- A specknit that reads the settings needs 0.9.
- Each change of the settings on the main branch ends the open reviews.
- An author without a signature is only a statement. `coordination.require_signatures` closes that.
- Whoever can push can delete a rejection. Git shows it.
- The key says nothing about who used it. `specknit review accept` asks a person on the terminal, which stops an accident and no intent.

## Related requirements

[specs/064-change-review](../../../specs/064-change-review/spec.md)

## References

- [Issue 202](https://github.com/Mkots/specknit/issues/202) with the agreed contract
- [ssh-keygen: signatures of files](https://man.openbsd.org/ssh-keygen#Y)

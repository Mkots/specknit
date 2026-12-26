# ADR-0011 — Demand a record for each removed requirement in CI

**Status** Accepted

**Date** 2026-12-26

**Scope** What `specknit gate` says about requirements that are gone

**Supersedes** None

<!--
  Status: Proposed, Accepted, Rejected, Deprecated or Superseded. Only a person accepts or rejects a proposal.

  To replace an accepted decision, write a new record and link the old one after "Supersedes". The old one stays accepted until a
  person accepts the new one. Then set its status to Superseded, and add a paragraph "Superseded by" with a link to the new
  record above. Do not change the reasons of an accepted record.

  Mention the ID of a requirement only inside a sentence. Alone on a line, it would define a requirement.
-->

## Context

If a branch deletes a requirement together with its tags, nothing is left that could fail. The gate looked only at the requirements that exist, so
the easiest way to get rid of a failing one was to delete it ([issue 164](https://github.com/Mkots/specknit/issues/164)).

[ADR-0008](0008-record-what-became-of-requirements-in-a-file-of-each.md) made the records of `changes.toml` voluntary and kept them from every
command with a verdict, so that nobody inherits evidence. It says to look at this again if a project wants to demand a record for each removal, and that
this would be a rule of the policy.

This rests on the assumption that CI has the target branch to compare with.

## Decision

`specknit gate` compares the requirements with its base. One that is gone needs a record that ends it. The rule of the policy is
`require_removal_record`, and all levels have it. With the profile `ci` a missing record is a defect, and with `local` a warning.

A record is still no evidence. It explains why something is gone, and says nothing about its successors, which need their own code and tests. ADR-0008
stays in force.

## Alternatives

- **Only warn, also in CI.** A list that nobody reads stops no agent.
- **Only from `standard` on.** The default would keep the hole, and most projects never choose a level.
- **Let `NO IMPACT` fail.** A pull request that only changes documents has to stay green.
- **A signature for each removal.** That needs keys, which most projects do not have. Whoever protects `specs/**` has it anyway.
- **Demand it in `lint`.** The lint has no base, and the history alone does not tell a removal of this branch from one years ago.

## Consequences

- A pull request that removes, renames or splits requirements fails in CI until it has records. That is new for projects without a setting.
- Without a base the gate cannot know what was removed. It says so, and it is an error in CI only if the project chose the rule.
- A record that nobody thought about passes as well. The report shows its reason and the name, so that a reviewer sees them.
- Look at this again if projects switch the rule off, or if people want to give the reason in another place than `changes.toml`.

## Related requirements

The rule is specified in `req:lifecycle/fr-009`, `req:lifecycle/fr-010` and `req:lifecycle/fr-011` in
[specs/053-lifecycle](../../../specs/053-lifecycle/spec.md), and the levels in `req:policy/fr-001` in [specs/041-policy](../../../specs/041-policy/spec.md).

## References

- [History of requirements](../../../docs/guides/history.md)
- [Policies](../../../docs/verification/policies.md)

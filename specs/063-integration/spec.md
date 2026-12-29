# Feature Specification: Integration with an attested verdict

**Feature Branch**: `063-integration`

**Created**: 2026-12-28

**Status**: Draft

**Input**: User description: "Integrate claimed work atomically with an attested verdict" (issue 206, step D of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decide who may attest work, and how sure it has to be (Priority: P1)

A team lets agents work on its tasks. It names those whose verdict about a change counts, apart from the people who make changes, and the level of enforcement that it wants at least.

**Why this priority**: Everything else in the integration, and the signed reviews of issue 207, relies on these settings.

**Independent Test**: Write the settings, and compare them with those of an earlier revision.

**Acceptance Scenarios**:

1. **Given** a member, **When** their key or name is also that of a verifier, **Then** the settings are refused.
2. **Given** a level above `advisory` and no verifier, **When** any command reads the settings, **Then** they are refused.
3. **Given** a change that adds a verifier or lowers the level, **When** `specknit policy diff` compares it with its base, **Then** both are shown as weaker.

### User Story 2 - Bring checked work to the main branch in one step (Priority: P1)

An agent finished its task. The main branch gets exactly the commit that was checked, together with an entry in the ledger that says who checked it, or nothing happens at all.

**Why this priority**: Without it, work whose claim was withdrawn can still reach the main branch, and nobody can tell afterwards who checked what.

**Independent Test**: Let one clone finish a claim, and another one take the task over between the check and the push.

**Acceptance Scenarios**:

1. **Given** a claim and a commit that fits it, **When** the owner runs `specknit claim finish`, **Then** the main branch and the ledger move together, and the task is finished for everybody.
2. **Given** a takeover, another commit on the main branch or a refusal of the remote after the check, **When** the push arrives, **Then** the main branch and the ledger stay as they were.
3. **Given** the level `checked`, **When** a developer submits the work, **Then** a verifier can finish it, and the developer cannot.
4. **Given** a change that adds its author to the verifiers, **When** the author finishes it, **Then** the settings of the main branch count, and it is refused.

### User Story 3 - Know that nothing goes around it (Priority: P2)

An administrator wants a guarantee and no agreement. The server refuses a main branch without a verdict, and a command shows whether it really does.

**Why this priority**: Only this makes a promise out of an agreement. Teams without access to the server can use the rest.

**Independent Test**: Install the hook in a bare repository, and push everything that must not get in.

**Acceptance Scenarios**:

1. **Given** the hook and the level `enforced`, **When** somebody pushes the main branch without an entry, with a verdict of a developer, or with one about another commit, **Then** the push is refused.
2. **Given** the level `enforced` and a remote without the hook, **When** a verifier finishes a claim, **Then** the command stops with exit code `2` and names what is missing.
3. **Given** a merge in the web interface, **When** somebody runs `specknit claim audit`, **Then** the merge is listed.

### Edge Cases

- One person has the key of a member and of a verifier.
- A verifier is removed, and nobody is left who could attest anything.
- The level stays the same, but rights on a forge take the place of a hook.
- The connection breaks after the push, and nobody knows whether it arrived.
- The settings, the level or the key of a verifier change after a task was finished.
- A verifier has to merge the main branch into the submitted commit.
- A new specification belongs to no task, so there is no claim for it.
- Git packs its branches, and calls the hook as if it deleted them.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The verifiers

`req:integration/fr-001#1`

`[coordination]` MUST have `verifiers`, a list of public SSH keys for each name, apart from `members`. The rules for names and keys are those of the members. A name or key that is in both lists is refused with exit code `2`, because whoever does the work must not be who attests it.

Needs: impl, test, req:claims/fr-009#1

#### FR-002: The lowest level

`req:integration/fr-002#1`

`coordination.minimum_enforcement` MUST be `advisory`, `checked` or `enforced`, and is `advisory` by default. The other two are refused without a verifier, exit code `2`. `coordination.enforced_by` MUST be `hook` or `forge`, and is `hook` by default. It says what keeps the main branch
from moving without a verdict. `forge` is a statement of the administrator, because nobody can see the rights on a forge from outside.

Needs: impl, test, req:integration/fr-001#1

#### FR-003: Weaker settings are shown

`req:integration/fr-003#1`

`specknit policy diff` MUST show as weaker a lower level, `forge` in place of `hook`, and each new key of a verifier, also that of a new one. The opposite of each is shown as stronger.

Needs: impl, test, impl:integration/fr-003-verifiers, req:policy-diff/fr-001#*

#### FR-004: Hand work over

`req:integration/fr-004#1`

`specknit claim submit` MUST check the commit of `HEAD` against the claims, push it to a branch below `specknit/submitted/`, and record it in the ledger, all in one step. A submitted claim keeps its files away from others and does not count for `max_active`. Nobody can take over, release, renew or
widen it. `specknit claim withdraw` MUST take it back. Whoever is not its owner has to give a reason.

Needs: impl, test, impl:integration/fr-004-command, impl:integration/fr-004-withdraw, req:claims/fr-007#1, req:stale-claims/fr-006#1

#### FR-005: The main branch and the verdict move together

`req:integration/fr-005#1`

`specknit claim finish` MUST judge the commit of `HEAD` and then move the main branch to exactly this commit in one atomic push with a finish entry. The entry names the claims with their generations, the base, the commit, digests of the settings of the base and of the requirements, and the verdict of
the gate with its profile and version. Nothing is sent if the working tree has changes, the commit does not contain the tip of the main branch, a claim is stale, ended or somebody else's, a file is outside of the claims, submitted work is missing or somebody else added to it, the settings of the work cannot be read, the entry would not count, or the gate does not pass. If the main branch moved or a
claim changed after the check, both branches stay as they are.

`--without-claim REASON` integrates a change that is about no task, and is refused if somebody has a claim for one of its files. `--merged` records a verdict for work that the main branch has already.

Needs: impl, test, impl:integration/fr-005-verdict, impl:integration/fr-005-judge, impl:integration/fr-005-again, impl:integration/fr-005-vouched, impl:integration/fr-005-rehearse, impl:integration/fr-005-push, req:claims/fr-002#1, req:stale-claims/fr-006#1

#### FR-006: The base decides who may judge

`req:integration/fr-006#1`

The policy, the level, the members and the verifiers MUST be those of the base, for the command and for everybody who reads the entry later. An entry that does not reach the level of its base has no effect and is listed. A finished task stays finished if the settings or the members change later. A verdict that somebody adds later MUST reach the level that the main branch had by then, as earlier entries of members show. Each entry counts by the settings of its own project. A verdict that no verifier signed is shown as reported, and one with such a signature
as attested. Below the demanded level, `specknit claim finish` stops before the gate with exit code `2` and names what is missing. `checked` needs an attested verdict. `enforced` also needs the hook, or the statement of the administrator, which the output repeats.

Needs: impl, test, impl:integration/fr-006-base, impl:integration/fr-006-settled, req:integration/fr-001#1, req:integration/fr-002#1

#### FR-007: Try the remote

`req:integration/fr-007#1`

`specknit claim doctor` MUST push a commit without an entry to `specknit/probe` and report what the remote does with it. It tells the hook apart from missing rights, a hook with only one of its two parts, and one that guards another branch. It exits with `1` if the demanded level is not reached. The main
branch and the ledger never change, and a probe that was accepted is removed if the remote allows that.

Needs: impl, test, impl:integration/fr-007-probe, req:integration/fr-002#1

#### FR-008: Find what went around it

`req:integration/fr-008#1`

`specknit claim audit` MUST list the commits on the main branch that no finish entry covers, on every level, and exit with `1` if there are any. It begins with the commit on which the first task was claimed, or with `--since`. Entries that do not count are listed as well.

Needs: impl, test, impl:integration/fr-008-history, req:integration/fr-005#1

#### FR-009: Finished tasks release others

`req:integration/fr-009#2`

A task with a finish entry that counts MUST be done for all claims, `tasks ready`, `tasks waves` and `tasks graph`, with
and without `--all`, also in another feature, whatever its box says. These plans ask no remote and use what the last
`specknit claim` in the clone has seen.

Needs: impl, test, impl:integration/fr-009-plan, impl:integration/fr-009-feature, req:claims/fr-003#1, req:project-plan/fr-002#*

#### FR-010: The hook

`req:integration/fr-010#1`

`specknit claim hook` MUST refuse a push to a bare repository whose main branch demands `enforced`, unless the main branch and the ledger move together, with one new finish entry that counts and is about exactly this move. This also holds for changes while the hook runs. It refuses `specknit/probe` like a
main branch without an entry, and to delete the main branch or the ledger. It reads the settings from the main branch, never from the push, runs no code of the project, and leaves the maintenance of Git and other branches alone, except for names that would block those of specknit. It refuses settings that cannot be read.

Needs: impl, test, req:integration/fr-006#1

### Key Entities

- **Verifier**: a person or a machine whose signed verdict about a change counts as attested. It has a key that no agent can read.
- **Level of enforcement**: how sure it is that the main branch only gets work that was claimed and checked.
- **Finish entry**: the record in the ledger that a commit was judged and integrated. It ends its claims.

## Assumptions

- The gate believes the test reports that it reads. A verifier therefore runs the tests itself, before `specknit claim finish`.
- Whoever administrates the server or the forge can change everything. The hook protects against mistakes and against members, not against them.
- Issue 207 needs people and their keys as well. It uses these lists and makes no third one.

# Integrate claimed work

A [claim](claims.md) keeps others away from a task. `specknit claim finish` brings its work to the main branch, together with an entry that says who checked what. Both arrive in one step, or
nothing changes: if somebody took the task over or the main branch moved after the check, the push has no effect.

*Since 0.9.0.*

```sh
specknit claim finish 5f2c9a1be07d4433-1    # judge HEAD, and move the main branch to it
```

No pull request, CI or account is needed. Everybody has to use specknit 0.9 before the first `finish`, because 0.8 does not know the new entries and refuses the ledger.

## What finish does

1. It takes the main branch, the settings and the claims from the remote.
2. It refuses if there are changes in no commit, or if `HEAD` does not contain the tip of the main branch.
3. It [checks the change](claims.md#check-a-change) against the claims. A stale claim has to be renewed first.
4. It runs [`specknit gate`](../verification/gate.md) in the `ci` profile, with the `specknit.toml` of the main branch. A change of settings, members or verifiers counts only for the next change.
5. It pushes exactly this commit to the main branch and the entry to the ledger, as one atomic push.

**Run your tests before.** The gate reads their reports and does not start them.

If the main branch moved, merge it or rebase, run the tests again, and repeat the command. The verdict is about one commit on one base, so there is no shortcut. The task is finished for everybody
as soon as the entry is there, and tasks that wait for it are ready. `specknit tasks` knows that from the last `specknit claim` in your clone.

Still, let the commit check the box in `tasks.md`: `specknit auto`, `specknit context` and people who read the file go by the boxes.

If the connection breaks, the result is `unknown` with exit code `2`. Repeat the command with the `--request` that it names, as for [other claims](claims.md#if-the-connection-breaks).

### A change without a task

A new specification belongs to no task, so nobody has a claim for it:

```sh
specknit claim finish --without-claim "Specify the export"
```

It is refused if the change has a file that somebody claimed.

## Choose a level

| Level | What it promises | What it needs |
|---|---|---|
| `advisory` | Whoever follows the steps is safe. The verdict is *reported*: it proves only that somebody says so | Nothing |
| `checked` | A verifier signed the verdict, so it is *attested*. Somebody can still push or merge past it, and `specknit claim audit` finds that afterwards | A verifier |
| `enforced` | The main branch moves only together with an attested verdict about exactly this commit | A verifier, and the hook on the server or the rights of a forge |

The lowest level that you accept is a setting. Only that on the main branch of the remote counts:

```toml
[coordination]
minimum_enforcement = "checked"   # default: "advisory"

[coordination.members]
alice = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGsRnVDOLGd7OIAqFc4cPJfl86kfUnwbuW/UqBP0Wllq"]

[coordination.verifiers]
ci = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICgU4xjuae5mhdjIpF1PaNbTXKyOTF+Wq3jcpZpVI1Ya"]
```

Below this level, `finish` stops with exit code `2` before it begins, and says what is missing. `specknit policy diff` shows a lower level and a new verifier as weaker.

Bring a higher level to the main branch with `specknit claim finish --without-claim "Raise the level"`, and not with a plain push. From this entry on, nobody can add a verdict about older commits with the rules that they had. Settings that specknit
cannot read are refused, because they would stop everybody.

If a repository has several projects, each entry counts by the settings of its own project. Commits stand as integrated for another project only if its level is reached, too. A hook guards with the settings of one project, see `--project`.

## Hand work over to a verifier

From `checked` on, a developer cannot finish their own work. They submit it:

```sh
specknit claim submit 5f2c9a1be07d4433-1
```

This checks the change, pushes it to `specknit/submitted/5f2c9a1be07d4433-1`, and records that. The claim keeps its files, and does not count for `max_active` any more. To submit another commit, repeat the command.

The verifier takes the branch, runs the tests, and finishes the claim:

```sh
git fetch origin
git checkout --detach origin/specknit/submitted/5f2c9a1be07d4433-1
git merge -S --no-edit origin/main   # only if the main branch moved
npm test                             # your tests, which write the reports
specknit claim finish 5f2c9a1be07d4433-1
```

Everybody can push to a branch, also to this one. So `finish` compares it with the commit that the owner submitted, and refuses commits on top of it that the verifier did not sign, such as a merge without `-S`. Commits that contain only [verdicts of reviewers](review-of-a-change.md) are fine, because the gate checks their signatures.

If the work is not good enough, send it back, so that its owner can go on: `specknit claim withdraw 5f2c9a1be07d4433-1 --reason "The tests fail"`. A claim that was submitted has to be withdrawn before somebody can take it over, release or renew it.

## Keep the key of the verifier away from agents

An agent that can read the key can attest its own work. Then the level is `checked` or `enforced` only by name.

- **In a team**, give the key to a machine that runs nothing but this: a protected secret of your CI that only jobs of the main branch get, or a server where nobody else signs in. The tests run code of the
  change, so do not let that code see the key. Run them in a job or container without it, and pass on only the reports.
- **Alone**, use a key that needs a touch, `ssh-keygen -t ed25519-sk` with a security key. An agent can ask for a signature and cannot give the touch. Or keep the key in another user account of your computer,
  and run the tests and `finish` there. A key without protection in your own account is no protection against your agents.

The key of a member cannot be that of a verifier too. specknit refuses such settings.

## Set up the remote

After each change here, ask what the remote really does:

```sh
specknit claim doctor
```

It pushes a commit without an entry to the branch `specknit/probe`, which nobody uses, and never touches the main branch. It exits with `1` if the level of your settings is not reached.

On every remote, protect `specknit/claims` as the [guide about claims](claims.md#set-up-the-remote) says.

### Bare Git, with access to the server

This is the only setup where specknit itself refuses. Install specknit on the server, and two hooks in the bare repository. They run no code and no tests of your project.

`hooks/pre-receive`:

```sh
#!/bin/sh
exec specknit claim hook pre-receive
```

`hooks/reference-transaction`:

```sh
#!/bin/sh
exec specknit claim hook reference-transaction "$1"
```

Make both executable with `chmod +x`. The first one explains a refusal. The second one looks while Git holds the branches, so nothing can change after it, and it also stops programs that merge on the server. `specknit claim doctor` notices if one is missing.

Then set `minimum_enforcement = "enforced"`. The hooks do nothing as long as the main branch has a lower level. They refuse

- the main branch without a finish entry, and an entry without the main branch
- a verdict that no verifier of the main branch signed, or one about another commit, base or settings
- a push that deletes the main branch, or deletes or shortens the ledger
- settings that specknit cannot read
- names that would block branches of specknit, such as `specknit/probe/x`

Other branches stay free. If the main branch has another name than `HEAD` of the bare repository, add `--branch NAME` to both. If `specknit.toml` is in a directory, add `--project DIR`.

- Git 2.28 or later is needed on the server, for `reference-transaction`, and `ssh-keygen` for the signatures.
- If only the second hook refuses, Git breaks the connection. You see `ref updates aborted by hook`, or over HTTP only that the connection ended.
- A program on the server can still delete the main branch after Git packed it (`git gc`), because Git asks the hook the same question for both.
- Whoever has a shell on the server can go around all this. In an emergency that is intended: `git -c core.hooksPath=/dev/null update-ref refs/heads/main COMMIT`. `specknit claim audit` shows it afterwards.

### Bare Git, without access to the server

Nothing on the remote can refuse, so `checked` is the highest level. Everything works as described, and `specknit claim audit` finds what somebody pushed directly.

### Gitea

1. Protect `main`. Allow pushes only for the account of the verifier, and merges for nobody. Let the rules apply to administrators, too.
2. Protect `specknit/claims`, and allow pushes for everybody who works on tasks.
3. Protect `specknit/probe` with the same list as `main`, so that `specknit claim doctor` can compare.
4. Set the level, and say that the forge has to keep it:

   ```toml
   [coordination]
   minimum_enforcement = "enforced"
   enforced_by = "forge"

   [coordination.verifiers]
   ci = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICgU4xjuae5mhdjIpF1PaNbTXKyOTF+Wq3jcpZpVI1Ya"]
   ```

specknit cannot see the rights of a forge. Each `finish` says so, and the level stays a statement of who set them up. Members can submit, and only the verifier can finish. Pull requests can still be used to discuss a change, but nobody can merge them.

### GitLab

The same with two differences:

- **Who may push.** On the free tier, `main` cannot be open to one named user. Use a deploy key: create an SSH key for the verifier, add it to the project with write access, and choose it as the only one that is *allowed to push* to the
  protected branch `main`. Set *allowed to merge* to *No one*.
- **Who creates that key.** GitLab gives the account that added the deploy key the same right, also without the key. Add it from an account that nobody works with, and that is a member of the project. Otherwise its owner, and all agents that push as this person, can push to `main`.

GitLab lets everybody merge who may push to the branch, also with *No one* under *allowed to merge*. So the account that added the key can merge as well. `specknit claim audit` lists both.

The verifier then pushes over SSH with the deploy key, which need not be the key that signs. `specknit/probe` gets the same protection as `main`.

If you want to merge in the web interface, use `checked`, see below.

### GitHub

Add a ruleset for `main` that restricts updates, and a second one for `specknit/probe` that restricts updates **and creations**: `specknit claim doctor` creates this branch each time, so without the second rule it reports that you could push there. Allow only the verifier to bypass them, for example a deploy key with write access. Then set `enforced_by = "forge"`, as for Gitea. Rulesets in private repositories need a paid plan.

### Merge in the web interface

A merge there moves the main branch alone, so no forge can give more than `checked` with it. CI may have tested another commit than the one that the merge made, and a claim can be taken over between the check and the merge.

- In the pull request, let CI run [`specknit claim check --base main --commits`](claims.md#in-ci).
- After the merge, let a verifier test the main branch and add the verdict:

  ```sh
  specknit claim finish 5f2c9a1be07d4433-1 --merged
  ```

  The work is what `HEAD` has and its first parent does not. If it was several commits, name the one before with `--from COMMIT`.

A claim that was taken over before the merge gets no verdict, and `audit` keeps showing the commit.

## Find what went around it

```sh
specknit claim audit
```

It lists every commit on the main branch that no finish entry covers, on every level, and exits with `1` if there is one. It begins where the first task was claimed, or after `--since COMMIT`. Run it regularly, for example each night in CI.

To clear a commit that is fine, let a verifier judge it: `specknit claim finish --without-claim "Merged by hand" --merged` on that commit. At `enforced` nothing clears it, because the promise was broken. Look at the commit, and go on with `--since`.

## What was tried

| Remote | Tried with specknit | Not tried |
|---|---|---|
| Bare Git | All levels, both hooks, races and forged entries, in the tests of specknit | A server over SSH or HTTP, only a path on the same computer |
| Gitea 28.5 | `enforced` with three accounts: a race, submit, finish, a direct push and a merge through the API, which were refused | Gitea Actions |
| GitLab.com, free tier | `enforced` with a deploy key as the only one that may push: submit, finish, `doctor`, and what the account that added the key can still do, which `audit` found. A takeover and another commit during the push, which GitLab refused as a whole | A second account, so that nobody works with the one that added the key |
| GitHub, private repository, Pro plan | `checked` with one account: a race, submit, finish, a takeover during the push, and `--merged` after a pull request. With a ruleset for `main`, a direct push, a merge through the API and a finish without the right to bypass were refused | A verifier that may bypass the ruleset, such as a deploy key, and a second account |

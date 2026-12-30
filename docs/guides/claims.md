# Claims of tasks

Several people, each with several agents, can work on one specification without starting the same task twice. `specknit claim` writes down who has which task,
on a branch of your Git remote. You need no server and no account, and any remote works: GitHub, GitLab, Gitea or a bare repository.

*Since 0.8.0.*

```sh
specknit claim take login/T001 billing/T002   # before you start
specknit claim list                           # who works on what
specknit claim release 5f2c9a1be07d4433-1     # you do not go on with it
```

A task has the ID group of its feature in front, as in [All features together](order-of-tasks.md#all-features-together). Each claim gets an ID. Keep it: whoever ends the claim needs it.

This is the only command of specknit that uses the network, see [SECURITY.md](../../SECURITY.md#programs-that-specknit-runs).

## What you can claim

The main branch of the remote decides, not your clone. A task is refused if

- it is done, needs something that is open, or is in a feature whose plan has problems
- it names a file that another claim has, or a directory with such a file
- it names no files, or has a prerequisite in words, and there is another claim. Nobody can tell what it changes, so it is claimed alone
- you have as many claims as `max_active` allows

The answer says why, and who is in the way. The exit code is `1` if a task was refused, also if you got the others. With `--all-or-nothing` you get all or none.

When the work is done, [`specknit claim finish`](integration.md) brings it to the main branch and ends the claim. *Since 0.9.0.*

When the box of a task is checked on the main branch, its claim keeps nobody away any more. If you give up a task, release the claim. If a repository has several specknit projects, a checked box counts
only for claims in the same project, so release a finished claim that others wait for.

`specknit tasks ready --all` leaves out what is claimed, and lets tasks wait that are in conflict with it. Without `--all`, the command looks at one feature and does not know claims. It works without a remote: it knows the claims that the last `specknit claim` in your clone has seen,
and says so. Another remote than `origin` needs `--remote`.

## When the main branch changes

A claim remembers what the task relies on: its text, files and prerequisites, the requirements that it names with everything that these need, and the files that are
[bound](../verification/gate.md#files-that-no-tag-reaches) to them. If one of these is different on the main branch, the claim is **stale**. Any other change leaves it alone.

```sh
specknit claim check 5f2c9a1be07d4433-1    # before each step, and before you integrate
```

```text
  billing/T001  stale, claim 5f2c9a1be07d4433-1, generation 1, alice
    ⚠ req:login/fr-001 is at #2, and was at #1  (billing/T001 → req:billing/fr-001#1 → req:login/fr-001#2)
```

Read what changed, and correct your work. Then accept it:

```sh
specknit claim renew 5f2c9a1be07d4433-1
```

You keep the claim and its ID. The answer lists everything that you accepted, also what changed after your last look. It is refused if the task names a file now that somebody else has.

- `specknit claim list` marks stale claims of everybody.
- **Changed settings** are shown and make no claim stale. The verdict about your work always uses those of the main branch.
- **`unknown`** means that nobody can compare the task, for example because the plan of its feature is broken on the main branch. The check fails then, too.

## Check a change

`specknit claim check` compares your change, committed or not, with your claims. It fails with exit code `1` if

- a claim is stale, missing, was taken over, or belongs to somebody else, or its task is done on the main branch
- a file is in none of the claims. The answer says who has it
- a `tasks.md` has any other change than the boxes of the claimed tasks

Pass the IDs of your claims. Without them, the check looks for claims of yours that the change is about, and cannot notice that another agent of yours has taken one over.

If the task needs a file that it does not name, add it, and say why. It is refused if somebody else has the file:

```sh
specknit claim widen 5f2c9a1be07d4433-1 --path src/lib.rs --reason "The new module has to be listed"
```

Specifications, `.specify/` and settings cannot be added. A task that is about them has to name them. A task that names no files may change any other file.

Main branch, settings and claims always come from the remote. `--base main` names its main branch, as `--branch` does. It accepts no commit, because one of your clone could contain the change already.

### In CI

```sh
specknit claim check --base main --commits
```

With `--commits`, the check looks at the commits that the main branch does not have, and leaves out files that the tests wrote. The change belongs to the members who signed its commits, or to their authors if you do not require signatures. CI needs the
history (`fetch-depth: 0`), and access to the remote. If signatures are required, each commit needs that of a member. Merges are not attributed to anybody, but what they change is checked.

Run it only for changes that carry out tasks. A new specification has no claim and would fail. The claim can still be taken over between the check and the merge. [Integrate claimed work](integration.md) closes that gap.

## Take over a task

Claims do not expire, because no clock is trusted by everybody. `specknit claim list` shows how old they are. If somebody is ill or an agent hangs, take the task over:

```sh
specknit claim takeover login/T001 --reason "The agent hangs"
```

The old claim ends. Whoever uses its ID is refused, also an old agent of yours.

## If the connection breaks

If the remote does not answer after specknit sent the claim, the result is `unknown` with exit code `2`. **Do not start to work then.** Repeat the command with the request that it names:

```sh
specknit claim take login/T001 --request 5f2c9a1be07d4433
```

You get the same claim if it arrived, and a new one if not. There is never a second one. A script can choose the ID itself, so that it knows it even if the command is killed.

## Settings

They are in `specknit.toml`, and only those on the main branch of the remote count:

```toml
[coordination]
require_signatures = true   # default: false
max_active = 5              # default: no limit

[coordination.members]
alice = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGsRnVDOLGd7OIAqFc4cPJfl86kfUnwbuW/UqBP0Wllq alice@laptop"]
bob = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICgU4xjuae5mhdjIpF1PaNbTXKyOTF+Wq3jcpZpVI1Ya", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGx6aEGBqUkJ8OWywc4byq4PGXi7XHfcAVun/1R+QVBP"]
```

`max_active` counts the claims of one owner on all machines.

## Who has a claim

Without signatures, the owner is `user.name` in Git. Everybody can write any name there, so the list says `(unconfirmed)`.

With SSH signatures, the owner is the member whose key signed the entry:

```sh
git config gpg.format ssh
git config user.signingkey ~/.ssh/id_ed25519.pub
```

With `require_signatures`, only entries of members in their own name count. specknit refuses to write another one, and `specknit claim list` shows those that somebody wrote in another way under "Not counted". Signatures need
`ssh-keygen`, which can be missing in containers. That is an error, and never an unsigned claim.

`--worker` and `--session` say which program works for you. Others see it, and nobody checks it.

## Several agents of one person

Let one controller claim for all of them. It names all tasks in one command and hands them out:

```sh
specknit claim take login/T002 billing/T001 billing/T003 --worker claude --json
```

### How many can take part

Each change waits for the one before. This was measured with one task for each worker, on a machine with 4 cores and with 100 ms added to each push:

| Workers | Each claims for itself | Four controllers claim for all |
|---|---|---|
| 4 | 2 seconds | – |
| 16 | 6 seconds | 1 second |
| 64 | 20 seconds | 1 second |
| 128 | 64 seconds, more than the default of `--wait` | 1 second |

So keep to a few dozen separate writers. specknit tries again for 60 seconds after others were faster, and `--wait SECONDS` changes that.

## Set up the remote

Nothing is needed to begin: the first claim creates the branch `specknit/claims`. Do not edit or merge it.

Protect the branch from being deleted and from forced pushes, and let everybody push who works on tasks. GitLab can do that on the free tier. If the ledger is deleted or replaced anyway, each clone that has seen it refuses to go on and says how to accept that.

Whoever can push can also ignore the claims. They help colleagues to stay out of each other's way, and are no protection against them, unless the remote [demands a verdict](integration.md#choose-a-level).

If you clone with `--depth` and all branches, specknit misses the start of the ledger and says so. Run `git fetch --unshallow` then.

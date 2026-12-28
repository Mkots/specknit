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

When the box of a task is checked on the main branch, its claim keeps nobody away any more. If you give up a task, release the claim. If a repository has several specknit projects, a checked box counts
only for claims in the same project, so release a finished claim that others wait for.

`specknit tasks ready --all` shows what could start, and does not know the claims. It works without a remote.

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

Whoever can push can also ignore the claims. They help colleagues to stay out of each other's way, and are no protection against them.

If you clone with `--depth` and all branches, specknit misses the start of the ledger and says so. Run `git fetch --unshallow` then.

# Review of a change by somebody else

A gate can say that every requirement has code and tests. It cannot say that anybody except the author has looked at them. `specknit review accept` signs the verdict of a reviewer about
one change, and `specknit gate` can demand it. You need no server and no forge: the verdict is a file in the change, and the signature is one of the SSH key that Git uses already.

*Since 0.9.0.* Without the settings below, nothing changes.

## Settings

They are in `specknit.toml`, next to the people from [Claims of tasks](claims.md#settings):

```toml
[coordination]
agents = ["claude"]          # members whose key a program uses

[coordination.members]
alice = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGsRnVDOLGd7OIAqFc4cPJfl86kfUnwbuW/UqBP0Wllq alice@laptop"]
bob = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICgU4xjuae5mhdjIpF1PaNbTXKyOTF+Wq3jcpZpVI1Ya"]
claude = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGx6aEGBqUkJ8OWywc4byq4PGXi7XHfcAVun/1R+QVBP"]

[[coordination.reviews]]
paths = ["src/**"]           # any member, also an agent

[[coordination.reviews]]
paths = ["src/payment/**", "specknit.toml"]
reviewers = ["alice", "bob"] # default: all members
require_person = true        # default: false, an agent is not enough
```

A file needs a review for **each** rule that fits it. One verdict of one person can satisfy all of them.

Only the settings of the trusted base count. A change that adds a reviewer or takes a rule out is judged by the rules from before. Protect `specknit.toml` with a rule of its own, as above. `specknit policy diff` lists fewer
rules, more reviewers and fewer agents as [weaker checks](../security/weaker-checks.md).

## Review a change

Check out the branch of the author, and see what is open:

```sh
specknit review check
```

```text
The change from 436ce78b5d2d to 1f0c5be27a90, with the settings of origin/main
  Made by alice

✘ src/** needs a review
    src/card.rs
    bob or claude can run `specknit review accept` or `specknit review reject`
```

Read the change. Then record your verdict:

```sh
specknit review accept
specknit review reject --reason "A declined card is charged"
```

specknit shows the files and requirements and asks you on the terminal. Commit the two new files in `.specify/change-reviews/`, and push them to the same branch. This commit does not make you an author.

`--preview` shows only what the verdict would be about. The commands compare with `origin/main`. `--trusted-base` names another revision, and specknit does not fetch it. A rejection fails the check until
its reviewer accepts the change, or until the change is a different one.

### An agent as a reviewer

Give it a key of its own, and list its name in `agents`. Then it is not asked on a terminal. If an agent works with the key of a person, its verdict is refused without a terminal. That keeps it from signing for the person by accident, but not on purpose: whoever can use
a key can sign with it.

## Who the author is

Everybody who signed, made, committed or co-authored a commit of the change is an author, and no author can review it. All keys of a member stand for the same person. A merge that Git makes without a conflict does not count.

Without signatures, an author is only a name in a commit, so the report calls it unconfirmed. Set `require_signatures = true` if that is not enough: then each commit needs the signature of a member.

## When a verdict ends

A verdict is about

- the changed files, with their content and mode before and after
- the requirements behind these files, and those that they rely on
- the settings of the trusted base

If one of them is different, the verdict is **outdated**, and `specknit review check` says what changed. Then review again. Anything else that happens on the main branch leaves it valid, also a merge or a rebase.

Verdicts of finished changes are of no use to specknit. You can keep them as a record or delete them.

## In the gate

```sh
specknit --profile ci gate --trusted-base origin/main
```

CI needs the whole history (`fetch-depth: 0`) and `ssh-keygen`. Without a trusted base, the gate fails with `--profile ci`, and warns on your computer. `specknit review check` gives the same verdict about the reviews alone, with exit code `1` if one is missing.

## What a signature proves

It proves that a key which your main branch lists signed a verdict about exactly this change. It proves neither that the reviewer understood the change nor that two names are two people. Whoever can push to the main branch without the gate also needs no review, so protect it.

You can check a record without specknit:

```sh
ssh-keygen -Y verify -f allowed_signers -I bob -n specknit-change-review -s RECORD.json.sig < RECORD.json
```

# Approvals

An agent that has to make a check pass can weaken the requirement instead of fixing the code. If you want to rule that
out, let a trusted person sign the documents that matter. This is off by default, and signatures in a project that does
not enable it have no effect.

**Set up.** Create a key with [Minisign](https://jedisct1.github.io/minisign/): `minisign -G`. Give it a password, and
keep the secret key out of the repository and away from agents and CI. Then add the public key, the second line of the
`.pub` file, to `specknit.toml`:

```toml
[approvals]
enabled = true
project = "my-shop"          # part of each signature, so choose a name of its own for each project

[approvals.keys]
ada = "RW..."

[[approvals.rules]]
paths = ["specs/*/spec.md", ".specify/memory/constitution.md", "specknit.toml"]
signers = ["ada"]
```

`*` stands for a part of a name and `**` for any number of directories. Paths start at the root of the project. If several
rules match a file, the signers of all of them may approve it. Everything else, such as plans and tasks, stays free. To
protect `specknit.toml` as well is optional: changes of the policy can then be approved like other changes.

**Approve.** Review the diff, sign, and commit the document together with its signature:

```sh
git diff origin/main -- specs/001-auth/spec.md
specknit approve specs/001-auth/spec.md     # asks for the password, writes spec.md.minisig
```

What counts is the file on your disk at that moment, so make sure that no agent is working on it. The document itself does
not change. Any later change of it, even of a line ending, needs a new approval: repeat the same command. Let Git keep the
line endings as they are, for example with `* text=auto eol=lf` in `.gitattributes`.

**Check.** `specknit check` and `specknit verify` need only the public keys and no network. They exit `1` if a protected
file has no valid signature of an allowed signer, and name the file and the reason. A signature that was copied from another
file or project is refused, and so are links in the place of protected files.

**Enforce it in CI.** A pull request can also change `specknit.toml`. With `--trusted-base`, the policy of the target branch
applies too:

```yaml
on: pull_request
jobs:
  approvals:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
          persist-credentials: false
      # install a released specknit here, not one that the pull request builds
      - run: specknit check --trusted-base "refs/remotes/origin/$GITHUB_BASE_REF"
```

It fails if the pull request changes the policy, even if it only adds something, unless `specknit.toml` is protected and
approved. It also fails if a protected file was deleted or moved, with or without its signature. There is nothing to sign
in that case: a maintainer looks at it and merges past the check. Make the job a required check, and require a
review of `.github/workflows/`, because a pull request can change the workflow as well.

To replace a key while `specknit.toml` is protected, first add the new key next to the old one and approve that with the
old one. In a second change, approve all files with the new key and remove the old one.

Which changes make a check weaker, and how to demand a signature for them, is described in [Weaker checks](weaker-checks.md).

**What a signature does not tell.** It says that this text was approved at some time, not that it is the latest one. Someone
can put back an older version with its old signature, and the check passes. `git log` and the diff of the pull request show
it.

The signatures are ordinary ones, so `minisign` can check them, and also make them if you pass the same trusted comment
with `-t`:

```sh
minisign -Vm specs/001-auth/spec.md -x specs/001-auth/spec.md.minisig -P RW...
# Trusted comment: specknit approval v1 project:my-shop path:specs/001-auth/spec.md
```

The path in the comment starts at the root of the repository. The post-quantum keys of Minisign 2 work too. Their
signatures are also called `.minisig` here, not `.minisig2`.

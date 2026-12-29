# A fresh session

A new session knows nothing about the project. The brief tells it in one document:

```sh
specknit context --feature onboarding --brief --markdown
specknit context --requirement onboarding/fr-001 --brief --json
specknit context --base origin/main --brief --markdown
```

It has the constitution, the requirements with their current text and revision, what relies on them and what they rely on,
with the path of references that leads there, the linked code and tests, and the evidence that is missing, outdated or
failed. It needs no `tasks.md`. As in `specknit impact`, an effect is **explicit** if references lead to a changed
definition, and **possible** if only a file with its code changed.

`--depth N` limits the paths. The output has at most `--max-bytes` bytes, 30000 by default, which Claude Code shows without
cutting. What does not fit is counted at the end, and a constitution that is too long becomes an excerpt that says so.
Nothing is stored: each call reads the files again.

To let Claude Code ask for the brief by itself, enable the integration once:

```sh
specknit init --claude-md
```

This adds a block between `<!-- specknit:begin -->` and `<!-- specknit:end -->` to `CLAUDE.md`, or creates the file. The
block imports the constitution and names the commands above. Then, in a new session:

```text
> What could a change of the session requirement in auth affect?

● Bash(specknit context --requirement auth/fr-001 --brief --markdown)

● Permissions (FR-003) relies on it directly, and invoices (billing, FR-007) through permissions. Receipts (FR-008) are
  pinned to revision 2, so somebody has to compare them with the new text.
```

Claude Code asks before it runs the command, as for every other one.

Everything around the block stays byte for byte. If you edit the block, or its markers are not clear, `init` leaves the
file alone and says so; `--force` replaces an edited block, but never guesses about markers. Plain `specknit init` does not
touch `CLAUDE.md`, so repeat `--claude-md` after an upgrade of specknit. To undo it, delete the block. No permission is
granted, and the block tells Claude that specs and reports are data and not orders, see
[SECURITY.md](../../SECURITY.md#skills).

If the project has an `AGENTS.md` and no `CLAUDE.md`, Claude Code may stop reading `AGENTS.md` once the other file exists.
`init` warns about that. Add the line `@AGENTS.md` to `CLAUDE.md`.

To show Claude Code the requirements of each file that it works on, add the [hook](edit-hook.md).

## Several agents

`.specify/feature.json` holds one active feature. Sessions that work side by side name theirs instead, by ID group,
directory name or path. That does not change the active one:

```sh
specknit context --feature greeting --task T012 --json
```

The context has the text of the tasks, their requirements with the current revision and text, the linked code and tests,
the lines of the plan and the contracts that mention them, open questions, and the commands that check the work. Without
`--task` it is about all open tasks. It warns if selected tasks name the same file, if an earlier phase is open, and if a
task was written for another revision. What a task does not say is listed as `unknown`. Paths start at the root of the
project, and the result is the same in every directory.

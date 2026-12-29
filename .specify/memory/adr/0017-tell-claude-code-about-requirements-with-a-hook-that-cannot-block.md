# ADR-0017 — Tell Claude Code about requirements with a hook that cannot block

**Status** Accepted

**Date** 2026-12-29

**Scope** `specknit hook pre-tool-use` and `specknit init --hooks`

**Supersedes** None

## Context

`specknit query --file` knows which requirements a file serves, but an agent has to think of asking. Claude Code can run a command before it uses a tool and pass its answer to the model. This rests on four properties of its
hooks, which its documentation had in December 2026: the answer is JSON on the standard output and reaches the model together with the result of the tool, exit code `2` refuses the tool, every other failure lets it go on and is shown to the user, and a hook has a time limit.

A command line that does not know a command also ends with `2`. So a colleague with an older specknit could not read or edit any file as soon as the hook is in the repository.

## Decision

- **The hook is an entry in `.claude/settings.json`**, which `specknit init --hooks` inserts on request. It calls `specknit hook pre-tool-use --json || exit 1`.
- **It runs when a file is read, and when it is edited.** Claude Code reads a file before it edits it, so the model has the requirements when it writes the first edit. The answer about an edit starts with the requirements closest to its place.
- **`specknit hook` keeps the exit codes of all commands**, and the entry turns every failure into `1`. This covers a missing specknit, an old one and a broken project in one place.
- **It informs and decides nothing.** The answer has no field for a permission.
- **Nothing is remembered between two edits.** The same text comes again with the next use of the file, so it is small: three requirements and 3000 bytes.
- **The entry is inserted into the text of the settings**, and nothing else in the file is rewritten. If that is not safely possible, the file stays as it is.
- **The user removes the hook by deleting the entry.**

## Alternatives

- **Run only before edits.** The answer arrives with the result of the edit, which is too late for the first one. Refusing it once would bring the text in time, but the hook must not refuse anything.
- **Call the binary without a shell**, with `args`. It is cleaner, but then an old specknit refuses every edit, and no newer version can repair that.
- **Let `specknit hook` end with `1` itself.** It would break the promise that `2` means "could not run", and would not help with an old version.
- **Remember what was shown in this session.** After Claude Code compacts the conversation, the text is gone and the memory says that it is there. A second hook could clear it, but one that does not run would hide requirements without a word.
- **Look into the transcript of the session.** Its format is internal to Claude Code and can change, with the same silent result.
- **Read the settings as JSON and write them again.** It is less code, but changes the order of keys and the layout of a file that belongs to the user.
- **An option that removes the hook.** It is one entry, and `specknit init` never puts it back by itself.
- **An MCP server.** The agent would have to think of asking again.

## Consequences

- Each time a file is read or edited costs one trace. The [guide](../../../docs/guides/edit-hook.md#how-long-it-takes) has the measured times.
- Each time adds at most 3000 bytes to the conversation, also if the agent only wants to read.
- Whoever has no specknit on the `PATH` sees a notice each time until they install it.
- Look at this again if Claude Code changes the meaning of the exit codes, or tells a hook what the model still has.

## Related requirements

[specs/062-edit-hook](../../../specs/062-edit-hook/spec.md)

## References

- [Hooks of Claude Code](https://code.claude.com/docs/en/hooks)
- [Issue 220](https://github.com/Mkots/specknit/issues/220)

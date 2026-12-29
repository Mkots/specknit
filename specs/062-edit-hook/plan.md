# Implementation Plan: Requirements before an edit

**Branch**: `062-edit-hook` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

`specknit hook pre-tool-use` reads the announcement of Claude Code from the standard input and answers with the requirements of the file. `specknit init --hooks`
adds the entry that calls it. [ADR-0017](../../.specify/memory/adr/0017-tell-claude-code-about-requirements-with-a-hook-that-cannot-block.md) has the decisions about both.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. `serde_json` gets the feature `raw_value`, which tells where a value is in the text

**Testing**: `tests/edit_hook.rs` for the answer, `tests/init_hooks.rs` for the settings

**Constraints**: Runs each time that a file is read or edited, so it does one trace and nothing else

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The links are those of the trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. `specknit hook` ends with `2` if it could not run. Only the entry in the settings turns that into `1`, because Claude Code takes `2` as a refusal of the edit, and shows the message of both |
| IV. The user's text is safe | Pass. The entry is inserted, and the rest of the file is not rewritten |
| V. One binary, no scripts | Pass. The entry calls the binary. `\|\| exit 1` is the only thing that the shell does |
| VI. Focused and simple | Pass. Asked for in issue 220, and optional |
| VII. Scope of responsibility | Pass. Whether the agent follows the text is up to it |

## Decisions

### Reading counts, too

Claude Code gives the model the answer of a hook together with the result of the tool. This was seen in version 2.1.358, with a stand-in for the model that records what it gets. A hook that runs only
before edits is therefore too late for the first edit. Claude Code reads a file before it edits it, so the answer about reading arrives in time.

### The place of the edit decides the order

This repository has files with more than ten tags, and always showing the first three would help nobody. Claude Code sends the text that it replaces, so the tags
closest to its end come first. All of them are explicit links, so this is an order and no guess.

### The nearest project of the file counts

Not that of the session: an agent can work in another worktree or in a package with specs of its own.

### The time limit is 10 seconds

An answer takes about 0.1 seconds here and 0.5 seconds with 10,000 requirements, see the [guide](../../docs/guides/edit-hook.md#how-long-it-takes). Ten
seconds are enough for a slow disk, and the default of Claude Code, ten minutes, would look like a hang.

### Another hook of specknit stays

Somebody may have changed the command, for example to `npx specknit`. Replacing it needs a record of what was written, as for `CLAUDE.md`. Deleting one entry and running the command again is simpler.

## Project Structure

```text
src/hook.rs              # the answer
src/scaffold/hooks.rs    # the entry in the settings
tests/edit_hook.rs
tests/init_hooks.rs
```

**Structure Decision**: The answer is a command of its own and no option of `specknit query`, because its input and output are a format of Claude Code.

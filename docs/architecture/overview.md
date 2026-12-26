# How specknit works

specknit is one executable without a service behind it. Everything it knows is in text files of your project, in Git.

```text
specs/NNN-name/spec.md     requirements with IDs and revisions
code and tests             tags in comments with the same IDs
reports of test runs       what passed, written by the test runners
reviews.json, edges.md     what people decided
```

Each command reads these files again, computes a report and prints it. Nothing is stored between two runs, so two runs over the
same files give the same answer. No command calls a model: that is up to the skills, which run in Claude Code and call the
commands.

- **The trace** is that of [flashtrace](https://flashtrace.github.io/), which is part of the executable. An unmodified
  `flashtrace` gives the same verdict on the same files, and your project stays usable without specknit.
- **Test runners** write reports, and specknit reads them. It starts no tests. JavaScript and TypeScript are parsed and never
  run.
- **The verdict** of [`specknit gate`](../verification/gate.md) repeats no rule of the other commands: it collects their answers.

## Principles

The [constitution](../../.specify/memory/constitution.md) has the principles of specknit, and the reasons for its larger decisions
are in [`.specify/memory/adr/`](../../.specify/memory/adr). These matter for users:

- **No silent failures.** What flashtrace skips without a word, specknit reports. A command that could not run never looks like a
  clean result.
- **Your text is safe.** Nothing that you wrote is overwritten unless you ask for it.
- **It works offline.** Templates and skills are part of the executable.

## Where the code is

[CONTRIBUTING.md](../../CONTRIBUTING.md#find-your-way-around-the-code) describes the modules and where a change goes. The format of
the test reports is in [`schemas/`](../../schemas/README.md), for [reporters of other runners](../guides/writing-a-reporter.md).

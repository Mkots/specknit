# Upgrading

1. Repeat the [installation](installation.md) with the new version. If you use the reporters for Vitest or Playwright, raise them to
   the same version.
2. Update the templates and skills in each project with `specknit init`.
3. Look at the guide for the version: [0.9](../migrations/0.9.md), [0.8](../migrations/0.8.md), [0.7](../migrations/0.7.md), [0.6](../migrations/0.6.md), [0.5](../migrations/0.5.md), [0.4](../migrations/0.4.md), [0.3](../migrations/0.3.md), [0.2](../migrations/0.2.md).

Before it changes something, `specknit init` can show what it is going to do:

```sh
specknit init --dry-run   # which files would be created, updated, kept or left unchanged
specknit init --diff      # the same, with the differences between the installed and the bundled text
specknit init             # do it
```

Both previews change nothing, also together with `--force`. Skills and templates that you edited are kept. `--diff` shows
their differences, too, so that you can copy what you like. The constitution and your own skills are never touched.

*Since 0.4.0.* An update keeps the [mode](modes.md) of the project.

If `CLAUDE.md` has the [block of specknit](../guides/brief.md), repeat `specknit init --claude-md`, too.

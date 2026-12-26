# specknit

**Verify what your AI agents actually built.**

Trace requirements to implementation, validate test evidence, detect outdated work and enforce quality policies in CI.

Requirements verification for AI-assisted development, in one executable without Python. It comes with skills for Claude Code, and the checks
[work without them](https://mkots.github.io/specknit/docs/guides/without-the-skills/). The IDs are those of
[flashtrace](https://flashtrace.github.io/). See the
[documentation](https://mkots.github.io/specknit/docs/) and the
[example](https://github.com/Mkots/specknit/tree/main/examples/turborepo).

```sh
npm install -g specknit
pnpm add -g specknit
```

To pin a version, for example in CI: `npm install -g specknit@VERSION`.

| Platform | Needs | Package with the executable |
|---|---|---|
| Linux x86-64 | glibc 2.34 or newer | `@mkots/specknit-linux-x64` |
| macOS Intel | macOS 11 or newer | `@mkots/specknit-darwin-x64` |
| macOS Apple Silicon | macOS 11 or newer | `@mkots/specknit-darwin-arm64` |

This package needs Node.js 18 or newer and starts the executable, which comes as an optional dependency. There are no
install scripts, no further downloads, and no need for Rust. For Alpine and Linux ARM64, use the static binaries of the
[releases](https://github.com/Mkots/specknit/releases).

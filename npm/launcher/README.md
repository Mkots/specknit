# specknit

Spec-driven development from the command line, with every requirement traceable by
[flashtrace](https://flashtrace.github.io/). See the
[documentation](https://github.com/Mkots/specknit#readme).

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

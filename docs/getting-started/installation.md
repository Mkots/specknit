# Installation

specknit is one executable for Linux and macOS, from npm or on its own.

```sh
npm install -g specknit   # or
pnpm add -g specknit
```

| Platform | Needs | Package with the executable |
|---|---|---|
| Linux x86-64 | glibc 2.34 or newer | `@mkots/specknit-linux-x64` |
| macOS Intel | macOS 11 or newer | `@mkots/specknit-darwin-x64` |
| macOS Apple Silicon | macOS 11 or newer | `@mkots/specknit-darwin-arm64` |

This takes Node.js 18 or newer, and no Rust. npm and pnpm choose the package for the platform as an optional dependency.
There are no install scripts and no further downloads. To pin a version, for example in CI, use
`npm install -g specknit@VERSION`. pnpm can refuse a version in the first day after its release.

## Without Node.js

The [releases](https://github.com/Mkots/specknit/releases) have the same executables, and two for Linux that are linked
statically and need no libraries: `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. Those run on Alpine, too.
Set `version` to the release you want:

```sh
version=0.4.0
name=specknit-v$version-$(uname -m)-unknown-linux-musl   # macOS: specknit-v$version-x86_64-apple-darwin or -aarch64-apple-darwin
url=https://github.com/Mkots/specknit/releases/download/v$version

curl --fail --location --remote-name-all "$url/$name.tar.gz" "$url/$name.tar.gz.sha256"
sha256sum --check "$name.tar.gz.sha256"                      # macOS: shasum -a 256 --check
gh attestation verify "$name.tar.gz" --repo Mkots/specknit   # optional: built by this repository

mkdir -p ~/.local/bin
tar -xzf "$name.tar.gz"
install -m 755 "$name/specknit" ~/.local/bin/specknit
```

On Apple Silicon, `uname -m` prints `arm64`, but the name of the archive has `aarch64`.

The Linux binaries are tested on the platform they are for. Those for macOS are built there, and only their format is
checked. The tests of the code run on macOS before each release, on Apple Silicon.

## From source

Use Rust 1.100 or newer. The binaries above need no Rust:

```sh
cargo install --locked --git https://github.com/Mkots/specknit --tag v0.4.0
```

Without `--tag` you get the current state of `main`.

Next: [the workflow in Claude Code](workflow.md), or [how to update](upgrading.md).

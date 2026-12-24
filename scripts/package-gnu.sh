#!/usr/bin/env bash
# Build and test the release archive for x86_64-unknown-linux-gnu in AlmaLinux 9,
# which has glibc 2.34. Linked with a newer glibc, the executable would print a
# warning on each start here, or not start. Needs Docker and a Rust toolchain.
# Usage: scripts/package-gnu.sh
set -euo pipefail
cd "$(dirname "$0")/.."

image=ghcr.io/almalinux/almalinux:9@sha256:b47d8370be0b2981b257c5ecbb02ead92be6c9a248502e84de149ee51c1eaf2f
toolchain=$(rustc --print sysroot)

docker run --rm --volume "$toolchain:$toolchain:ro" --volume "$PWD:$PWD" --workdir "$PWD" \
  --env "TOOLCHAIN=$toolchain" "$image" bash -euc '
    dnf install --assumeyes --quiet gcc git-core gzip tar
    PATH=$TOOLCHAIN/bin:$PATH
    target=x86_64-unknown-linux-gnu
    scripts/package.sh "$target"
    scripts/smoke-test.sh dist/*-"$target".tar.gz
  '

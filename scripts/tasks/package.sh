#!/usr/bin/env bash
# Build a release archive and try it. *-musl needs musl-tools, *-linux-gnu needs Docker.
# Usage: mise run package x86_64-unknown-linux-musl
set -euo pipefail
cd "$(dirname "$0")/../.."

target=${1:?"name the Rust target, such as x86_64-unknown-linux-musl"}
rustup target add "$target"
case "$target" in
  x86_64-unknown-linux-gnu) scripts/package-gnu.sh ;;
  *) scripts/package.sh "$target" ;;
esac
# The smoke test is for Linux.
case "$target" in
  *-linux-*) scripts/smoke-test.sh dist/*-"$target".tar.gz ;;
esac

#!/usr/bin/env bash
# Install the Rust version that Cargo.toml promises, and make it the default.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' Cargo.toml)
rustup toolchain install "$version" --profile minimal
rustup default "$version"

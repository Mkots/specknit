#!/usr/bin/env bash
# The tag names the version in Cargo.toml and is on main.
# Usage: scripts/ci/check-tag.sh v0.1.0
set -euo pipefail
cd "$(dirname "$0")/../.."

tag=$1
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
if [ "$tag" != "v$version" ]; then
  echo "::error::The tag is $tag, but Cargo.toml has version $version"
  exit 1
fi
if ! git merge-base --is-ancestor HEAD origin/main; then
  echo "::error::The tagged commit is not on main"
  exit 1
fi

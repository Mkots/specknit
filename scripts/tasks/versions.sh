#!/usr/bin/env bash
# Rust and flashtrace in mise.toml, the npm packages and the documentation have the versions of Cargo.toml.
# Usage: mise run versions
set -euo pipefail
cd "$(dirname "$0")/../.."

minimum=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' Cargo.toml)
rust=$(sed -n 's/^rust = { version = "\([^"]*\)".*/\1/p' mise.toml)
case "$rust" in
  "$minimum" | "$minimum".*) ;;
  *)
    echo "mise.toml has Rust ${rust:-?}, but rust-version in Cargo.toml is ${minimum:-?}" >&2
    exit 1
    ;;
esac

pin=$(sed -n 's/^flashtrace = "=\(.*\)"$/\1/p' Cargo.toml)
flashtrace=$(sed -n 's/^"cargo:flashtrace" = "\(.*\)"$/\1/p' mise.toml)
if [ -z "$pin" ] || [ "$pin" != "$flashtrace" ]; then
  echo "mise.toml has flashtrace ${flashtrace:-?}, but Cargo.toml has ${pin:-?}" >&2
  exit 1
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
for manifest in packages/*/package.json; do
  found=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' "$manifest")
  if [ "$found" != "$version" ]; then
    echo "$manifest has version ${found:-?}, but Cargo.toml has $version" >&2
    exit 1
  fi
done

installation=docs/getting-started/installation.md
if ! grep --quiet --line-regexp --fixed-strings "version=$version" "$installation" ||
  ! grep --quiet --fixed-strings -- "--tag v$version" "$installation"; then
  echo "$installation does not have version $version" >&2
  exit 1
fi

#!/usr/bin/env bash
# Build the release archive for one Linux or macOS target and its checksum: dist/
# Usage: scripts/package.sh x86_64-unknown-linux-musl
set -euo pipefail
cd "$(dirname "$0")/.."

target=$1
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
name="specknit-v$version-$target"

# The oldest macOS that the README promises. npm/verify.mjs checks it.
export MACOSX_DEPLOYMENT_TARGET=11.0

cargo build --release --locked --target "$target"

rm -rf "dist/$name"
mkdir -p "dist/$name"
cp "target/$target/release/specknit" README.md LICENSE "dist/$name/"
cp assets/templates/LICENSE-spec-kit "dist/$name/"
if tar --version | grep -q GNU; then
  options=(--owner=0 --group=0 --numeric-owner --sort=name)
else
  # macOS: bsdtar, which would add extended attributes as extra files
  export COPYFILE_DISABLE=1
  options=(--uid 0 --gid 0 --numeric-owner --no-xattrs)
fi
tar -czf "dist/$name.tar.gz" -C dist "${options[@]}" "$name"
rm -r "dist/$name"
sha256=(sha256sum)
command -v sha256sum > /dev/null || sha256=(shasum -a 256)
(cd dist && "${sha256[@]}" "$name.tar.gz" | tee "$name.tar.gz.sha256")

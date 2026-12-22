#!/usr/bin/env bash
# Build the release archive for one Linux target and its checksum: dist/
# Usage: scripts/package.sh x86_64-unknown-linux-musl
set -euo pipefail
cd "$(dirname "$0")/.."

target=$1
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
name="specknit-v$version-$target"

cargo build --release --locked --target "$target"

rm -rf "dist/$name"
mkdir -p "dist/$name"
cp "target/$target/release/specknit" README.md LICENSE "dist/$name/"
cp assets/templates/LICENSE-spec-kit "dist/$name/"
tar --create --gzip --file "dist/$name.tar.gz" --directory dist \
  --owner=0 --group=0 --numeric-owner --sort=name "$name"
rm -r "dist/$name"
(cd dist && sha256sum "$name.tar.gz" | tee "$name.tar.gz.sha256")

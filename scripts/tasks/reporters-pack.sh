#!/usr/bin/env bash
# Put the tarballs of the reporters, as npm gets them, into a directory.
# Usage: scripts/tasks/reporters-pack.sh OUT
set -euo pipefail
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."

pnpm install --frozen-lockfile
pnpm run build
rm -f "$out"/mkots-specknit-vitest-*.tgz "$out"/mkots-specknit-playwright-*.tgz \
  "$out"/mkots-specknit-reporter-sdk-*.tgz
for package in vitest playwright reporter-core; do
  (cd "packages/$package" && pnpm pack --pack-destination "$out" > /dev/null)
done

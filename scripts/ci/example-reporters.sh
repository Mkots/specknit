#!/usr/bin/env bash
# Install examples/turborepo with the reporters of this commit instead of the
# published ones. Changes the settings of its workspace, so it is only for CI.
# Usage: scripts/ci/example-reporters.sh PACKAGES
set -euo pipefail
packages=$(cd "$1" && pwd)
cd "$(dirname "$0")/../../examples/turborepo"

{
  echo "overrides:"
  for name in vitest playwright; do
    echo "  \"@mkots/specknit-$name\": \"file:$(ls "$packages/mkots-specknit-$name"-*.tgz)\""
  done
} >> pnpm-workspace.yaml
pnpm install --no-frozen-lockfile

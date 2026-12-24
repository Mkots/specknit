#!/usr/bin/env bash
# Build and test the npm packages in packages/. Leaves a report for `mise run dogfood`.
# Usage: mise run reporters
set -euo pipefail
cd "$(dirname "$0")/../.."

pnpm install --frozen-lockfile
pnpm run build
pnpm run check
pnpm test

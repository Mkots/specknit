#!/usr/bin/env bash
# Build and test the npm packages of the checkout in the current directory, for
# replay.sh. The script is that of the new commit, also in an old checkout.
# Usage: scripts/ci/replay-tests.sh
set -euo pipefail

pnpm run build
pnpm test

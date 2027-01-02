#!/usr/bin/env bash
# Build the npm packages of the checkout in the current directory, and run the files in
# REPLAY_TESTS, for replay.sh. The script is that of the new commit, also in an old checkout.
# Usage: REPLAY_TESTS=... scripts/ci/replay-tests.sh
set -euo pipefail

pnpm run build
mapfile -t tests <<< "$REPLAY_TESTS"
pnpm test "${tests[@]}"

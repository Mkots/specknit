#!/usr/bin/env bash
# Run the old tests of the npm packages on their new code, and write the answer into
# the summary. See docs/verification/old-tests.md. Needs the report of `mise run
# reporters`, which is the run of the new tests, and `specknit` in the PATH.
# Usage: scripts/ci/replay.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

base=origin/${GITHUB_BASE_REF:-main}
rm -rf .specknit/replay
mkdir -p .specknit/replay/new-new
cp .specknit/results/reporters.json .specknit/replay/new-new/
node examples/turborepo/scripts/replay.mjs "$base" "$PWD/scripts/ci/replay-tests.sh"

#!/usr/bin/env bash
# Whether tests of the npm packages changed together with their code, as the output
# `state` of a step: `ready` or `nothing`.
# Usage: scripts/ci/replay-plan.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

base=origin/${GITHUB_BASE_REF:-main}
plan=$("${SPECKNIT:-target/debug/specknit}" replay plan --base "$base" --json)
state=$(jq -er .state <<< "$plan")
jq -r '.left_out[] | "inconclusive: \(.requirement) \(.test): \(.reason)"' <<< "$plan"
echo "state=$state" | tee -a "${GITHUB_OUTPUT:-/dev/null}"

#!/usr/bin/env bash
# `mise run reporters` and `mise run site` at the same time. Shows the output of
# both, also if one of them fails.
# Usage: scripts/ci/web.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

pnpm install --frozen-lockfile
pnpm run build
log=$(mktemp)
trap 'rm -f "$log"' EXIT
scripts/tasks/reporters.sh --prepared > "$log" 2>&1 &
reporters=$!
code=0
scripts/tasks/site.sh --prepared || code=$?
result=0
wait "$reporters" || result=$?
cat "$log"
[ "$code" != 0 ] || code=$result
exit "$code"

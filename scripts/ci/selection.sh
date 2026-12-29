#!/usr/bin/env bash
# Shadow only. Never execute a command supplied by the change under review.
set -euo pipefail
base="origin/${GITHUB_BASE_REF:-main}"
files=$(mktemp)
trap 'rm -f "$files"' EXIT
full() { echo "Full suite: $1"; exit 0; }
git diff --no-renames --name-only -z "$base...HEAD" -- > "$files" || full "unknown base"
[ -s "$files" ] || full "empty change"
while IFS= read -r -d '' file; do
  case "$file" in
    tests/common/* | tests/fixtures/* | */pnpm-lock.yaml | */Cargo.lock) full "shared input" ;;
    docs/* | README.md | CONTRIBUTING.md | packages/* | site/* | tests/*.rs) ;;
    *) full "unbounded change" ;;
  esac
done < "$files"
"${SPECKNIT:-target/debug/specknit}" --profile ci tests --base "$base" --json |
  jq -ec '.execution | select(.version == 1 and .state != "unresolved") |
    {scope, state, suites, units: [.units[].id]}' || full "no reliable selection"

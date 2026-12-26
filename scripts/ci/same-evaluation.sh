#!/usr/bin/env bash
# Two runners tested and evaluated the same commit, and both came to the same
# result, byte for byte.
# Usage: scripts/ci/same-evaluation.sh FILE FILE
set -euo pipefail

for file in "$1" "$2"; do
  # An empty or broken report must not count as equal.
  jq --exit-status '.verdict == "pass" and (.requirements | length > 0)' "$file" > /dev/null || {
    echo "::error::$file is not the report of a gate that passed"
    exit 1
  }
done
if ! diff --unified "$1" "$2"; then
  echo "::error::Two runners evaluated the same commit differently"
  exit 1
fi

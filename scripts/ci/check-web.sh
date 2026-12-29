#!/usr/bin/env bash
# Require both complete suites from this run before evaluating their contents.
set -euo pipefail
for source in reporters site; do
  jq -es --arg source "$source" --arg commit "$GITHUB_SHA" --arg run "github-$GITHUB_RUN_ID" '
    length == 1 and (.[0] |
      .sourceId == $source and .complete == true and .commit == $commit and .runId == $run)
  ' ".specknit/results/$source.json" >/dev/null || {
    echo "::error::Missing, stale or incomplete web results for $source"
    exit 1
  }
done

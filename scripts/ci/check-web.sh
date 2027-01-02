#!/usr/bin/env bash
# Require both complete suites, with all their shards, from this run before evaluating their contents.
set -euo pipefail
for source in reporters site; do
  jq -es --arg source "$source" --arg commit "$GITHUB_SHA" --arg run "github-$GITHUB_RUN_ID" '
    all(.[]; .sourceId == $source and .complete == true and .commit == $commit and .runId == $run)
    and (.[0].shard.total as $total | all(.[]; .shard.total == $total)
      and (map(.shard.index) | sort) == [range(1; $total + 1)])
  ' ".specknit/results/$source"*.json >/dev/null || {
    echo "::error::Missing, stale or incomplete web results for $source"
    exit 1
  }
done

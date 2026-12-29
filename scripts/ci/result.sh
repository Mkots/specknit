#!/usr/bin/env bash
# The result of all jobs of ci.yml. A job may be skipped only if the job
# `changes` has the output false for it.
# Usage: NEEDS='${{ toJSON(needs) }}' scripts/ci/result.sh
set -euo pipefail

jq --exit-status --raw-output '
  . as $jobs
  | .changes.outputs as $wanted
  | ($wanted | keys - ($jobs | keys)) as $missing
  | to_entries
  | map(select(
      .value.result != "success"
      and (.value.result != "skipped" or $wanted[.key] != "false")
    ))
  | (.[] | "::error::The job \(.key) has the result \(.value.result)"),
    ($missing[] | "::error::No result for job \(.)"),
    (length == 0 and ($missing | length) == 0)' <<< "$NEEDS"

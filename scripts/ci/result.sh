#!/usr/bin/env bash
# The result of all jobs of ci.yml. A job may be skipped only if the job
# `changes` has the output false for it.
# Usage: NEEDS='${{ toJSON(needs) }}' scripts/ci/result.sh
set -euo pipefail

jq --exit-status --raw-output '
  .changes.outputs as $wanted
  | to_entries
  | map(select(
      .value.result != "success"
      and (.value.result != "skipped" or $wanted[.key] != "false")
    ))
  | (.[] | "::error::The job \(.key) has the result \(.value.result)"),
    length == 0' <<< "$NEEDS"

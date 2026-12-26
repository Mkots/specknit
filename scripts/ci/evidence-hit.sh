#!/usr/bin/env bash
# A test has a hit in code that only its child process runs.
# Needs specknit on PATH and the evidence of `mise run evidence`.
set -euo pipefail
cd "$(dirname "$0")/../.."

specknit verify --evidence target/specknit/evidence --json | jq --exit-status '
  .execution.pairs[]
  | select((.requirement | startswith("req:verify/fr-006#")) and .name == "results_older_than_the_code_are_refused")
  | .result == "hit" and .targets[0].function == "Checked::age"'

#!/usr/bin/env bash
# What the gate says about specknit itself on this runner, for same-evaluation.sh.
# Needs the results of `mise run reporters`, `mise run site`, and `test` or `evidence`.
# Usage: scripts/ci/evaluation.sh FILE
set -euo pipefail

cargo run --locked --quiet -- --profile ci gate --json --no-github-actions \
  --revision-base "origin/${GITHUB_BASE_REF:-main}" \
  --trusted-base "origin/${GITHUB_BASE_REF:-main}" > "$1"

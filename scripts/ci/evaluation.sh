#!/usr/bin/env bash
# What the gate says about specknit itself on this runner, for same-evaluation.sh.
# Needs the results of `mise run reporters`, `mise run site`, and `test` or `evidence`.
# With SPECKNIT, it uses that executable instead of building one.
# Usage: scripts/ci/evaluation.sh FILE
set -euo pipefail

[ -n "${SPECKNIT:-}" ] || cargo build --locked
"${SPECKNIT:-target/debug/specknit}" --profile ci gate --json --no-github-actions \
  --revision-base "origin/${GITHUB_BASE_REF:-main}" \
  --trusted-base "origin/${GITHUB_BASE_REF:-main}" > "$1"

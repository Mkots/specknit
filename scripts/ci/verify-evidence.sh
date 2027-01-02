#!/usr/bin/env bash
# The strict verdict and child-process assertion concern the same collection.
# With SPECKNIT, it uses that executable instead of building one.
set -euo pipefail
[ -n "${SPECKNIT:-}" ] || cargo build --locked
"${SPECKNIT:-target/debug/specknit}" --profile ci verify --evidence target/specknit/evidence --json |
  scripts/ci/evidence-hit.sh --stdin

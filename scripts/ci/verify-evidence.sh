#!/usr/bin/env bash
# The strict verdict and child-process assertion concern the same collection.
set -euo pipefail
cargo run --locked --quiet -- --profile ci verify --evidence target/specknit/evidence --json |
  scripts/ci/evidence-hit.sh --stdin

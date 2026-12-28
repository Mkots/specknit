#!/usr/bin/env bash
# The evidence has what a child process of a test runs, and shows a test without
# a hit. Needs the results of `mise run evidence`.
# Usage: mise run evidence-checks
set -euo pipefail
cd "$(dirname "$0")/../.."

cargo build --locked
PATH=$PWD/target/debug:$PATH
scripts/ci/evidence-hit.sh
scripts/ci/evidence-gap.sh

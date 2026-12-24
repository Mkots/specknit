#!/usr/bin/env bash
# A test without a hit is found although the suite covers everything.
# Needs specknit and cargo-nextest on PATH.
set -euo pipefail
cd "$(dirname "$0")/../.."

collect=$PWD/scripts/evidence/collect.sh
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp -R tests/fixtures/evidence/gap "$scratch/gap"
cd "$scratch/gap"

"$collect"
specknit verify --evidence target/specknit/evidence --min-hit-percent 50
code=0
specknit verify --evidence target/specknit/evidence --min-hit-percent 51 || code=$?
if [ "$code" != 1 ]; then
  echo "51 percent: the exit code is $code instead of 1" >&2
  exit 1
fi

#!/usr/bin/env bash
set -euo pipefail
options=(--locked)
if [ "$GITHUB_JOB" = reuse ]; then
  options=(--archive-file "$RUNNER_TEMP/tests.tar.zst" --extract-to "$PWD" --workspace-remap "$PWD")
fi
if [ "$PART" != 1/1 ]; then
  options+=(--partition "hash:$PART")
fi
code=0
cargo nextest run --no-fail-fast "${options[@]}" || code=$?
mkdir -p target/partition
echo "$GITHUB_JOB $PART $GITHUB_SHA" > target/partition/identity
cp .specknit/runs/*.json target/partition/
find target -path '*/nextest/default/junit.xml' -exec cp {} target/partition/ \;
exit "$code"

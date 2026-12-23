#!/bin/sh
# Cargo's target runner: give each attempt of a test a directory of its own for
# its profiles and those of its child processes, and write down whose they are.
set -eu

if [ -z "${NEXTEST_ATTEMPT:-}" ]; then
  # nextest only lists the tests, or somebody else runs a program
  LLVM_PROFILE_FILE=/dev/null exec "$@"
fi

mkdir -p "$SPECKNIT_EVIDENCE/$NEXTEST_RUN_ID"
dir=$(mktemp -d "$SPECKNIT_EVIDENCE/$NEXTEST_RUN_ID/XXXXXXXXXX")
mkdir "$dir/raw"
for name in RUN_ID BINARY_ID TEST_NAME ATTEMPT STRESS_CURRENT; do
  eval "printf '%s=%s\n' NEXTEST_$name \"\$NEXTEST_$name\""
done > "$dir/attempt"
# the test binary, and the programs of its package that it can start
{
  printf '%s\n' "$1"
  env | sed -n 's/^NEXTEST_BIN_EXE_[^=]*=//p' | sort -u
} > "$dir/objects"

LLVM_PROFILE_FILE="$dir/raw/%p-%m.profraw" exec "$@"

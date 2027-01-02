#!/bin/sh
# Run the tests and keep, for each attempt, which code it executed:
# target/specknit/evidence/RUN/ATTEMPT/. Start it in the root of the workspace.
# Arguments go to `cargo nextest run`.
# Needs cargo-nextest 0.9.116 or newer, `rustup component add llvm-tools`, and
# specknit 0.10.0 or newer on PATH or in SPECKNIT, which the tests may build.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
host=$(rustc -vV | sed -n 's/^host: //p')
SPECKNIT_LLVM="$(rustc --print sysroot)/lib/rustlib/$host/bin"
SPECKNIT_EVIDENCE=$PWD/target/specknit/evidence
export SPECKNIT_LLVM SPECKNIT_EVIDENCE
for tool in llvm-profdata llvm-cov; do
  if [ ! -x "$SPECKNIT_LLVM/$tool" ]; then
    echo "evidence: $tool is missing, run: rustup component add llvm-tools" >&2
    exit 2
  fi
done

if [ -z "${SPECKNIT:-}" ] && ! command -v specknit > /dev/null; then
  echo "evidence: specknit is missing, add it to PATH or name it in SPECKNIT" >&2
  exit 2
fi

# Earlier runs say nothing about this one.
rm -rf "$SPECKNIT_EVIDENCE"
mkdir -p "$SPECKNIT_EVIDENCE"

runner=CARGO_TARGET_$(printf '%s' "$host" | tr 'a-z.-' 'A-Z__')_RUNNER
tests=0
# build scripts are instrumented as well, and their profiles are not needed
env "$runner=$here/runner.sh" RUSTC_WORKSPACE_WRAPPER="$here/rustc.sh" \
  LLVM_PROFILE_FILE=/dev/null cargo nextest run "$@" || tests=$?

# An export of everything would take megabytes for each test.
for run in "$SPECKNIT_EVIDENCE"/*/; do
  [ -d "$run" ] || continue
  LLVM_PROFILE_FILE=/dev/null "${SPECKNIT:-specknit}" coverage-files \
    --run-id "$(basename "$run")" > "$run/files" || {
    echo "evidence: specknit does not tell which files matter, so there is no coverage" >&2
    exit 2
  }
done

find "$SPECKNIT_EVIDENCE" -mindepth 2 -maxdepth 2 -type d -print0 |
  xargs -0 -n 1 -P "$(getconf _NPROCESSORS_ONLN)" "$here/export.sh" || {
  echo "evidence: the coverage is incomplete" >&2
  [ "$tests" != 0 ] || tests=2
}
exit "$tests"

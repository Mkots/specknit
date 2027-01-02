#!/usr/bin/env bash
# Check specknit with specknit. Needs the results of `mise run reporters`,
# `mise run site` and `mise run test`.
# With SPECKNIT, it uses that executable instead of building one.
# Usage: mise run dogfood
set -euo pipefail
cd "$(dirname "$0")/../.."

[ -n "${SPECKNIT:-}" ] || cargo build --locked
specknit() { "${SPECKNIT:-target/debug/specknit}" "$@"; }
specknit --profile ci lint
specknit --profile ci trace

# These take long and only read, so they run at the same time. Their output comes
# in this order, and all of it also if one of them fails.
base=origin/${GITHUB_BASE_REF:-main}
scratch=$(mktemp -d)
checks=()
trap 'kill ${checks[@]+"${checks[@]}"} 2>/dev/null || true; rm -rf "$scratch"' EXIT
check() {
  local name=$scratch/${#checks[@]}
  # Each has a summary of its own, as they would write into the same file.
  (
    [ -z "${GITHUB_STEP_SUMMARY:-}" ] || export GITHUB_STEP_SUMMARY=$name.summary
    [ -z "${GITHUB_OUTPUT:-}" ] || export GITHUB_OUTPUT=$name.outputs
    specknit --profile ci "$@"
  ) > "$name.log" 2>&1 &
  checks+=($!)
}
check verify
# The same results once more, together with scenarios, edge cases and reviews.
# What this branch does to the checks themselves, see docs/security/weaker-checks.md.
check policy diff --base "$base"
# A text that changed since main needs a new revision, see docs/guides/revisions.md.
check gate --revision-base "$base" --trusted-base "$base"
# The part of this branch. A change of src/ or packages/ has to lead to a requirement.
check gate --base "$base"
check status --base "$base"
code=0
for index in "${!checks[@]}"; do
  result=0
  wait "${checks[$index]}" || result=$?
  [ "$code" != 0 ] || code=$result
  name=$scratch/$index
  cat "$name.log"
  [ ! -s "$name.summary" ] || cat "$name.summary" >> "$GITHUB_STEP_SUMMARY"
  [ ! -s "$name.outputs" ] || cat "$name.outputs" >> "$GITHUB_OUTPUT"
done
checks=()
[ "$code" = 0 ] || exit "$code"

flashtrace
# The task lists of all features make one valid plan.
specknit tasks waves --all
# What the reporters wrote about real runs.
for reporter in vitest playwright node-test; do
  specknit reporter conformance ".specknit/conformance/$reporter"
done
# The gate accepts no file without a requirement, except for those in .specify/adoption.json.
specknit --profile ci adoption

# The installed templates and skills match assets/. This works on a copy, so it changes nothing here.
specknit check
copy=$scratch/copy
mkdir "$copy"
cp -R .specify .claude CLAUDE.md "$copy"
specknit init --force --claude-md --hooks "$copy" > /dev/null
for path in .specify .claude CLAUDE.md; do
  diff -r "$path" "$copy/$path" || {
    echo "The installed copies are outdated, run: cargo run -- init --force --claude-md --hooks" >&2
    exit 1
  }
done

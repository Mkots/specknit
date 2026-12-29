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
specknit --profile ci verify
# The same results once more, together with scenarios, edge cases and reviews.
# What this branch does to the checks themselves, see docs/security/weaker-checks.md.
specknit --profile ci policy diff --base "origin/${GITHUB_BASE_REF:-main}"
# A text that changed since main needs a new revision, see docs/guides/revisions.md.
specknit --profile ci gate --revision-base "origin/${GITHUB_BASE_REF:-main}" \
  --trusted-base "origin/${GITHUB_BASE_REF:-main}"
# The part of this branch. A change of src/ or packages/ has to lead to a requirement.
specknit --profile ci gate --base "origin/${GITHUB_BASE_REF:-main}"
specknit --profile ci status --base "origin/${GITHUB_BASE_REF:-main}"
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
copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
cp -R .specify .claude CLAUDE.md "$copy"
specknit init --force --claude-md --hooks "$copy" > /dev/null
for path in .specify .claude CLAUDE.md; do
  diff -r "$path" "$copy/$path" || {
    echo "The installed copies are outdated, run: cargo run -- init --force --claude-md --hooks" >&2
    exit 1
  }
done

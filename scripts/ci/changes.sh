#!/usr/bin/env bash
# Which jobs of ci.yml the changes since BASE can affect, as outputs of a step:
# NAME=true or NAME=false for each job. `lint` and `test` always run.
# Without a BASE, or if it does not exist, all jobs run.
# Usage: scripts/ci/changes.sh [BASE]
set -euo pipefail

base=${1:-}
# The names are those of the jobs, as result.sh compares them.
all="evidence example msrv package npm reporters"

# The jobs that a file can affect, apart from `lint` and `test`. A file that no
# line names needs all jobs. This includes src/, assets/, Cargo.*, mise.*,
# ci.yml, and this script.
jobs_for() {
  case "$1" in
    # `package` and `npm` go together: npm gets the executables of the archives.
    npm/verify-reporters.mjs) echo reporters ;;
    npm/targets.mjs) echo package npm reporters ;;
    npm/* | scripts/tasks/npm.sh) echo package npm ;;
    scripts/package.sh | scripts/package-gnu.sh | scripts/smoke-test.sh | scripts/tasks/package.sh) echo package npm ;;

    packages/*/test/*) ;;
    packages/* | package.json | pnpm-lock.yaml | pnpm-workspace.yaml) echo reporters example ;;
    tsconfig.json | tsdown.config.ts | scripts/tasks/reporters-pack.sh) echo reporters example ;;
    scripts/tasks/reporters-packed.sh) echo reporters ;;

    tests/fixtures/runners/*) echo reporters evidence msrv ;;
    tests/*) echo evidence msrv ;;
    scripts/evidence/* | scripts/ci/evidence-*.sh | .config/nextest.toml | specknit.toml) echo evidence ;;
    scripts/ci/install-minimum-rust.sh) echo msrv ;;
    examples/* | scripts/ci/example-*.sh) echo example ;;

    # `lint` and `test` read these, or another workflow does.
    site/* | specs/* | docs/* | schemas/* | benches/* | .specify/* | .claude/*) ;;
    README.md | CONTRIBUTING.md | SECURITY.md | CLAUDE.md) ;;
    vitest.config.ts | osv-scanner.toml | .gitignore | .ignore | .specknitignore) ;;
    scripts/tasks/reporters.sh | scripts/tasks/site.sh | scripts/tasks/dogfood.sh | scripts/tasks/versions.sh) ;;
    scripts/ci/check-tag.sh) ;;
    .github/dependabot.yml | .github/rulesets/*) ;;
    .github/workflows/release.yml | .github/workflows/security.yml | .github/workflows/site.yml) ;;

    *) echo "$all" ;;
  esac
}

# The reason of the first file that needs a job is kept in reason_JOB.
need() {
  local reason=$1 job name
  shift
  for job in "$@"; do
    name=reason_$job
    [ -n "${!name:-}" ] || printf -v "$name" '%s' "$reason"
  done
}

files=$(mktemp)
trap 'rm -f "$files"' EXIT
# shellcheck disable=SC2046,SC2086 # lists of jobs are split into words
if [ -z "$base" ]; then
  need "everything was asked for" $all
elif ! git rev-parse --verify --quiet --end-of-options "$base^{commit}" > /dev/null; then
  need "the base does not exist" $all
# A renamed file counts with both of its names.
elif ! git diff --name-only --no-renames -z "$base...HEAD" -- > "$files"; then
  need "the changes are unknown" $all
elif [ ! -s "$files" ]; then
  need "nothing changed" $all
else
  while IFS= read -r -d '' file; do
    need "$(printf '%q' "$file")" $(jobs_for "$file")
  done < "$files"
fi

summary=${GITHUB_STEP_SUMMARY:-/dev/null}
printf '| Job | Runs | Because of |\n|---|---|---|\n| `lint`, `test` | yes | always |\n' >> "$summary"
for job in $all; do
  name=reason_$job
  reason=${!name:-}
  if [ -n "$reason" ]; then
    echo "$job=true" | tee -a "${GITHUB_OUTPUT:-/dev/null}"
    echo "| \`$job\` | yes | \`$reason\` |" >> "$summary"
  else
    echo "$job=false" | tee -a "${GITHUB_OUTPUT:-/dev/null}"
    echo "| \`$job\` | no | no change affects it |" >> "$summary"
  fi
done

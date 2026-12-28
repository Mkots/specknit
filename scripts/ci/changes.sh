#!/usr/bin/env bash
# Which jobs of ci.yml the changes since BASE can affect, as outputs of a step:
# NAME=true or NAME=false for each job. The jobs without an output always run.
# Without a BASE, or if it does not exist, all jobs run.
# `quick` is for pull requests: a change of the program or its tests selects no
# further job. These jobs run after the merge.
# Usage: scripts/ci/changes.sh [BASE [quick|full]]
set -euo pipefail

base=${1:-}
mode=${2:-full}
# The names are those of the jobs, as result.sh compares them.
all="evidence example msrv package npm reporters"

# The jobs that a file can affect, apart from those that always run. A file that no
# line names needs all jobs. This includes src/, assets/, Cargo.*, mise.*,
# ci.yml, and this script.
jobs_for() {
  if [ "$mode" = quick ]; then
    case "$1" in
      tests/fixtures/runners/*) echo reporters; return ;;
      src/* | assets/* | tests/* | Cargo.toml | Cargo.lock | specknit.toml) return ;;
    esac
  fi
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
    examples/* | scripts/ci/example-*) echo example ;;

    # The jobs that always run read these, or another workflow does.
    site/* | specs/* | docs/* | schemas/* | benches/* | .specify/* | .claude/*) ;;
    README.md | CONTRIBUTING.md | SECURITY.md | CLAUDE.md) ;;
    vitest.config.ts | osv-scanner.toml | .gitignore | .ignore | .specknitignore) ;;
    scripts/tasks/reporters.sh | scripts/tasks/site.sh | scripts/tasks/dogfood.sh | scripts/tasks/versions.sh) ;;
    scripts/tasks/evidence-checks.sh) echo evidence ;;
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

unaffected="no change affects it"
[ "$mode" != quick ] || unaffected="no change needs it before the merge"
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
printf '| Job | Runs | Because of |\n|---|---|---|\n| `lint`, `web`, `test`, `dogfood` | yes | always |\n' >> "$summary"
for job in $all; do
  name=reason_$job
  reason=${!name:-}
  if [ -n "$reason" ]; then
    echo "$job=true" | tee -a "${GITHUB_OUTPUT:-/dev/null}"
    echo "| \`$job\` | yes | \`$reason\` |" >> "$summary"
  else
    echo "$job=false" | tee -a "${GITHUB_OUTPUT:-/dev/null}"
    echo "| \`$job\` | no | $unaffected |" >> "$summary"
  fi
done

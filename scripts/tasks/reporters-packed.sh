#!/usr/bin/env bash
# Pack the reporters as npm gets them. They have what npm needs, and give the same reports
# with the lowest supported runners and with those of the fixtures.
# Usage: mise run reporters-packed
set -euo pipefail
cd "$(dirname "$0")/../.."

scripts/tasks/reporters-pack.sh dist/reporters
npm/verify-reporters.mjs dist/reporters
check() {
  echo "Vitest $1, Playwright $2"
  tests/fixtures/runners/generate.sh dist/reporters --check "$1" "$2" > dist/reporters/run.log 2>&1 || {
    cat dist/reporters/run.log
    exit 1
  }
}
check 4.1.0 1.50.0
check "$(node -p 'require("./tests/fixtures/runners/package.json").devDependencies.vitest')" \
  "$(node -p 'require("./tests/fixtures/runners/package.json").devDependencies["@playwright/test"]')"

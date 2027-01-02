#!/usr/bin/env bash
# Build and test the website in site/. Leaves the page in site/dist and a report for `mise run dogfood`.
# With CHROMIUM_PATH, it uses that browser instead of the one of Playwright.
# With --unchecked, it leaves out the types, which the job `web` of CI checks.
# Arguments after that go to Playwright.
# Usage: mise run site
set -euo pipefail
cd "$(dirname "$0")/../.."
check=true
if [ "${1:-}" = --unchecked ]; then
  check=false
  shift
fi
export ASTRO_TELEMETRY_DISABLED=1

pnpm install --frozen-lockfile
pnpm run build
cd site
if "$check"; then
  pnpm run check
fi
if [ -n "${CI:-}" ] && [ -z "${CHROMIUM_PATH:-}" ] && command -v chromium >/dev/null; then
  if pnpm exec node -e 'require("@playwright/test").chromium.launch({executablePath: process.argv[1]}).then(b => b.close())' "$(command -v chromium)"; then
    CHROMIUM_PATH=$(command -v chromium)
    export CHROMIUM_PATH
  fi
fi
if [ -z "${CHROMIUM_PATH:-}" ]; then
  # Only CI may install packages of the system.
  pnpm exec playwright install ${CI:+--with-deps} chromium
fi
pnpm run build:site
pnpm test "$@"

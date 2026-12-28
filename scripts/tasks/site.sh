#!/usr/bin/env bash
# Build and test the website in site/. Leaves the page in site/dist and a report for `mise run dogfood`.
# With CHROMIUM_PATH, it uses that browser instead of the one of Playwright.
# Usage: mise run site
set -euo pipefail
cd "$(dirname "$0")/../.."
export ASTRO_TELEMETRY_DISABLED=1

if [ "${1:-}" != --prepared ]; then
  pnpm install --frozen-lockfile
  pnpm run build
fi
cd site
pnpm run check
if [ -z "${CHROMIUM_PATH:-}" ]; then
  # Only CI may install packages of the system.
  pnpm exec playwright install ${CI:+--with-deps} chromium
fi
pnpm run build:site
pnpm test

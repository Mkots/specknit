#!/bin/sh
# Run the tests of the projects with the packed reporters.
# Usage: generate.sh PACKAGES [--check VITEST PLAYWRIGHT]
#
# PACKAGES has the tarballs of the reporters. Without --check, the reports in
# */reports/ are written again, see README.md. With it, these versions of the
# runners have to report the same.
set -eu
# the reports are the same in CI
export SPECKNIT_RUN_ID=local
packages=$(cd "$1" && pwd)
mode=${2:-}
cd "$(dirname "$0")"
here=$PWD
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R package.json monorepo outcomes "$work"
cd "$work"
# npm 10 cannot resolve the peer dependencies of some older runners ("edgesOut")
npm install --loglevel error --no-audit --no-fund --save-dev ${3:+--legacy-peer-deps} \
  "$packages"/mkots-specknit-vitest-*.tgz "$packages"/mkots-specknit-playwright-*.tgz \
  ${3:+"vitest@$3"} ${4:+"@playwright/test@$4"} >&2

# failing tests are part of the fixture, a missing report is not
vitest() {
  (cd "$work/$1/packages/$2" && "$work/node_modules/.bin/vitest" run) || true
}
playwright() {
  (cd "$work/$1/packages/$2" && "$work/node_modules/.bin/playwright" test) || true
}

for project in monorepo outcomes; do
  rm -rf "$project/reports"
  mkdir "$project/.specify"
done
vitest monorepo cart &
vitest monorepo orders &
playwright monorepo e2e &
vitest outcomes unit &
playwright outcomes e2e &
wait

status=0
for report in monorepo/reports/cart.json monorepo/reports/orders.json monorepo/reports/e2e.json \
  outcomes/reports/unit.json outcomes/reports/e2e.json; do
  if [ "$mode" = --check ]; then
    node "$here/normalize.mjs" "$here/$report" > expected.json
    node "$here/normalize.mjs" "$report" > found.json
    diff expected.json found.json || { echo "$report differs" >&2; status=1; }
  else
    cp "$report" "$here/$report"
  fi
done
exit $status

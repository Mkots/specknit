#!/bin/sh
# Write the reports in */reports/ again, see README.md.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R package.json monorepo outcomes "$work"
(cd "$work" && npm install --silent --no-audit --no-fund)

# vitest PROJECT PACKAGE; failing tests are part of the fixture
vitest() {
  (cd "$work/$1/packages/$2" &&
    "$work/node_modules/.bin/vitest" run --reporter=json --outputFile.json="$work/$1/reports/$2.json") || true
}
playwright() {
  (cd "$work/$1/packages/$2" &&
    PLAYWRIGHT_JSON_OUTPUT_NAME="$work/$1/reports/$2.json" \
      "$work/node_modules/.bin/playwright" test --reporter=json) || true
}

rm -f "$work"/*/reports/*.json
vitest monorepo cart
vitest monorepo orders
playwright monorepo e2e
vitest outcomes unit
playwright outcomes e2e

for project in monorepo outcomes; do
  mkdir -p "$project/reports"
  for report in "$work/$project"/reports/*.json; do
    sed "s|$work/$project|/fixture|g; s|$work|/fixture|g" "$report" > "$project/reports/$(basename "$report")"
  done
done

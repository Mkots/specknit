#!/bin/sh
# Collect the evidence in */evidence/ again, see README.md.
set -eu
cd "$(dirname "$0")"
collect=$PWD/../../../scripts/evidence/collect.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for project in cases gap; do
  rm -rf "$project/evidence" "$project/junit.xml"
  cp -R "$project" "$work"
  (cd "$work/$project" && cargo generate-lockfile --offline && "$collect")
  sed "s|$work/$project|/fixture|g" "$work/$project/target/nextest/default/junit.xml" > "$project/junit.xml"
  for run in "$work/$project"/target/specknit/evidence/*; do
    for attempt in "$run"/*; do
      # a name that stays the same makes a small difference in Git
      name=$(sed -n 's/^NEXTEST_BINARY_ID=//p; s/^NEXTEST_TEST_NAME=//p; s/^NEXTEST_ATTEMPT=//p' "$attempt/attempt" |
        tr -s ':\n' '--')
      out=$project/evidence/$(basename "$run")/${name%-}
      mkdir -p "$out"
      cp "$attempt/attempt" "$out"
      sed "s|$work/$project|/fixture|g" "$attempt/coverage.json" > "$out/coverage.json"
    done
  done
done

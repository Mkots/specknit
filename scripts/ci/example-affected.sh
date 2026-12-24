#!/usr/bin/env bash
# A change of one requirement in examples/turborepo needs the tests of one
# package only. Commits and changes files, so it is only for CI.
# Usage: scripts/ci/example-affected.sh
set -euo pipefail
cd "$(dirname "$0")/../../examples/turborepo"

# What example-reporters.sh changed is not part of the change to check.
git add .
git -c user.name=CI -c user.email=ci@example.com commit --quiet --allow-empty --message "The reporters of this commit"
rm -r .specknit/results

sed -i 's/not interpret it\./not interpret it. Quotes count as markup./' specs/002-escaping/spec.md
node scripts/test-affected.mjs HEAD
reports=$(ls .specknit/results)
if [[ $reports != web.json ]]; then
  echo "expected only the report of apps/web, got: $reports" >&2
  exit 1
fi
verdict=$(specknit --profile ci gate --base HEAD --no-github-actions)
echo "$verdict"
grep --quiet "1 of 3 requirements evaluated" <<< "$verdict"

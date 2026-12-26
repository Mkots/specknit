#!/usr/bin/env bash
# Prepare npm for the first release of a package: reserve the names with an empty version
# 0.0.0, and let the workflow release.yml publish them without a token.
# Run it once, after `npm login`. It can be repeated if it stops halfway.
# Usage: npm/bootstrap.sh [NAME...]   # without a name: all packages
set -euo pipefail

npm() { npx --yes npm@12.2.3 "$@"; }

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"

user=$(npm whoami)
if [ "$user" != mkots ]; then
  echo "npm knows you as $user, but the packages are in the scope of mkots" >&2
  exit 1
fi

if [ $# -eq 0 ]; then
  set -- @mkots/specknit-linux-x64 @mkots/specknit-darwin-x64 @mkots/specknit-darwin-arm64 \
    @mkots/specknit-vitest @mkots/specknit-playwright @mkots/specknit-reporter-sdk specknit
fi
for name in "$@"; do
  if [ -z "$(npm view "$name" name 2> /dev/null || true)" ]; then
    cat > package.json << JSON
{
  "name": "$name",
  "version": "0.0.0",
  "description": "Reserved for the first release of specknit",
  "license": "MIT",
  "repository": { "type": "git", "url": "git+https://github.com/Mkots/specknit.git" }
}
JSON
    npm publish --access public
  fi
  npm trust github "$name" --file release.yml --repository Mkots/specknit --environment npm --allow-publish --yes
done

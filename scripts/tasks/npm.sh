#!/usr/bin/env bash
# Build the npm packages from the archives in dist/ and try them.
# Usage: mise run npm [--all]   # --all: fail if the archive of a platform is missing
set -euo pipefail
cd "$(dirname "$0")/../.."

npm/build.mjs dist dist/npm "$@"
npm/verify.mjs dist/npm dist "$@"
npm/smoke-test.mjs dist/npm

# The reporters have no executable. They are published together with the rest.
scripts/tasks/reporters-pack.sh dist/npm
npm/verify-reporters.mjs dist/npm

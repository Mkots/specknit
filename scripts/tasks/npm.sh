#!/usr/bin/env bash
# Build the npm packages with the executables from the archives in dist/ and try
# them. The reporters are packed by reporters-packed.sh.
# Usage: mise run npm [--all]   # --all: fail if the archive of a platform is missing
set -euo pipefail
cd "$(dirname "$0")/../.."

npm/build.mjs dist dist/npm "$@"
npm/verify.mjs dist/npm dist "$@"
npm/smoke-test.mjs dist/npm

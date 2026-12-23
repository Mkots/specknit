#!/usr/bin/env bash
# Install a release archive the way the README describes, and use it.
# Usage: scripts/smoke-test.sh dist/specknit-v0.1.0-x86_64-unknown-linux-musl.tar.gz
set -euo pipefail

archive=$(realpath "$1")
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$(dirname "$0")/../Cargo.toml")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

fail() {
  echo "smoke test failed: $1" >&2
  exit 1
}

(cd "$(dirname "$archive")" && sha256sum --check "$(basename "$archive").sha256")
mkdir "$dir/bin" "$dir/project"
tar --extract --file "$archive" --directory "$dir/bin" --strip-components=1
export PATH="$dir/bin:$PATH"
[ "$(command -v specknit)" = "$dir/bin/specknit" ] || fail "specknit is not on PATH"
[ "$(specknit --version)" = "specknit $version" ] || fail "wrong version"

cd "$dir/project"
specknit init
specknit check
specknit feature new "Password login" --short-name login --json
specknit plan setup
specknit tasks setup
specknit lint --html-report "$dir/lint.html"
grep -q "</html>" "$dir/lint.html" || fail "the HTML report is incomplete"

# the new requirements have no code yet
code=0
specknit trace > "$dir/trace.txt" || code=$?
[ "$code" = 1 ] || fail "trace exited with $code instead of 1"
grep -q "req:login/fr-001#1" "$dir/trace.txt" || fail "trace does not name the requirement"
code=0
specknit trace --feature nope 2> /dev/null || code=$?
[ "$code" = 2 ] || fail "a command that cannot run exited with $code instead of 2"

echo "smoke test passed: $(basename "$archive")"

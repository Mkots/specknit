#!/bin/sh
# Turn the profiles of one attempt into coverage.json, which specknit reads.
set -eu
dir=$1

fail() {
  echo "evidence: $(tr '\n' ' ' < "$dir/attempt"): $1" >&2
  exit 1
}

set -- "$dir"/raw/*.profraw
[ -e "$1" ] || exit 0 # specknit reports that there is no coverage
"$SPECKNIT_LLVM/llvm-profdata" merge --sparse --output "$dir/profile" "$@" || fail "cannot merge the profiles"

set --
while IFS= read -r object; do
  set -- "$@" --object "$object"
done < "$dir/objects"
"$SPECKNIT_LLVM/llvm-cov" export --instr-profile "$dir/profile" "$@" \
  --skip-functions --skip-expansions --skip-branches \
  > "$dir/partial.json" 2> "$dir/messages" || fail "$(cat "$dir/messages")"
# llvm-cov only warns if a program was built again after the test
if grep -q "mismatched data" "$dir/messages"; then
  fail "$(cat "$dir/messages")"
fi
mv "$dir/partial.json" "$dir/coverage.json"
rm -r "$dir/raw" "$dir/profile" "$dir/objects" "$dir/messages"

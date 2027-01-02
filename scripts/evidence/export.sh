#!/bin/sh
# Turn the profiles of one attempt into coverage.json, which specknit reads. Only
# with the files that `specknit coverage-files` lists for it in ../files.
set -eu
dir=$1

fail() {
  echo "evidence: $(tr '\n' ' ' < "$dir/attempt"): $1" >&2
  exit 1
}

set -- "$dir"/raw/*.profraw
[ -e "$1" ] || exit 0 # specknit reports that there is no coverage
value() { sed -n "s/^NEXTEST_$1=//p" "$dir/attempt"; }
files=$(BINARY=$(value BINARY_ID) TEST=$(value TEST_NAME) ATTEMPT=$(value ATTEMPT) awk -F '\t' '
  $1 == ENVIRON["BINARY"] && $2 == ENVIRON["TEST"] && $3 == ENVIRON["ATTEMPT"] { found = 1; if ($4 != "") print $4 }
  END { if (!found) exit 3 }
' "$(dirname "$dir")/files") || {
  [ "$?" = 3 ] || fail "cannot read the list of files"
  # It verifies no requirement.
  rm -r "$dir/raw" "$dir/objects"
  exit 0
}
if [ -z "$files" ]; then
  # Without files, llvm-cov would export all of them.
  echo '{"type":"llvm.coverage.json.export","data":[]}' > "$dir/coverage.json"
  rm -r "$dir/raw" "$dir/objects"
  exit 0
fi
"$SPECKNIT_LLVM/llvm-profdata" merge --sparse --output "$dir/profile" "$@" || fail "cannot merge the profiles"

# The first program comes without an option, as it would be a file otherwise.
set --
while IFS= read -r object; do
  [ "$#" = 0 ] || set -- "$@" --object
  set -- "$@" "$object"
done < "$dir/objects"
while IFS= read -r file; do
  set -- "$@" "$file"
done << END
$files
END
"$SPECKNIT_LLVM/llvm-cov" export --instr-profile "$dir/profile" "$@" \
  --skip-functions --skip-expansions --skip-branches \
  > "$dir/partial.json" 2> "$dir/messages" || fail "$(cat "$dir/messages")"
# llvm-cov only warns if a program was built again after the test
if grep -q "mismatched data" "$dir/messages"; then
  fail "$(cat "$dir/messages")"
fi
mv "$dir/partial.json" "$dir/coverage.json"
rm -r "$dir/raw" "$dir/profile" "$dir/objects" "$dir/messages"

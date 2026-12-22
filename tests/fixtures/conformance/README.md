# Conformance fixtures

`cases/<name>/` is a project; `expected/<name>.json` and `expected/<name>.txt` are what the
official flashtrace 0.15.1 binary prints for it with `--json` and `-v`.
`tests/conformance.rs` compares `specknit trace` with them.

After adding a case or raising the pinned flashtrace version, regenerate the
expected files with the matching official binary and review the diff:

    cargo install flashtrace --version 0.15.1 --locked
    FLASHTRACE_BIN=flashtrace UPDATE_EXPECTED=1 cargo test --test conformance

With `FLASHTRACE_BIN` alone, the test also checks that the expected files still
match that binary. CI does this on Linux.

#!/bin/sh
# Cargo's RUSTC_WORKSPACE_WRAPPER: instrument the crates of the workspace, not
# their dependencies.
exec "$@" -C instrument-coverage

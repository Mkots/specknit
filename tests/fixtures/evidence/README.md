# Evidence of real test runs

`gap/` has two passing tests for one requirement, of which only one runs the code. `cases/` has one test for each case that
the execution evidence has to tell apart. `junit.xml` and `evidence/` in both are what cargo-nextest and
`scripts/evidence/` wrote, with `/fixture` in place of the directory they ran in. `tests/execution.rs` copies a project,
puts its own directory there and runs `specknit verify`.

`./generate.sh` runs the tests again and replaces the evidence. It needs what `scripts/evidence/collect.sh` needs, also `specknit`. After
that, review the difference and run `cargo nextest run`.

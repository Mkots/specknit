# Material for the review of assertions

`project/` is a small shop whose tests all pass, although most of them prove little. `second-test/` adds a test and a helper
for the lockout, without a change of the requirement. `expected.json` has the conditions that a review has to find in both
states (`first`, `second`), with their verdict and the place of the evidence. `unspecified` stands for a question about the
spec instead of a verdict.

`tests/test_review.rs` checks the expectation without a model: it applies each `break` to the production code. The tests
of the project have to notice it if the condition is covered, and must not if it is not.

## Try the skill

CI does not call a model, so do this by hand after a change of the skill. Copy the project out of this repository, because
the reviewer must not see the expectation:

```sh
cp -R tests/fixtures/test-review/project /tmp/shop
cp -R tests/fixtures/test-review/second-test /tmp/second-test
cd /tmp/shop
specknit init && git init -b main && git add --all && git commit -m "Add the shop"
cargo nextest run
claude
```

1. Run `/specknit-review-tests --feature shop` and `/specknit-review-tests --feature otp`, and compare with `first`.
2. Run `cp -R /tmp/second-test/. .` and `cargo nextest run`, then `/specknit-review-tests --base main`, and compare with
   `second`. Only the lockout is in the scope.
3. `git status --short` shows the same before and after each review.

The words differ from run to run, and one condition may be split into several. The verdict and the place should agree. A
further finding is fine if it is right: check it with a `break` and add it.

## Last result

2026-12-24, with reviewers of the type `Plan` in Claude Code 2.1.357, which got only the message of the skill:

- `first`: all verdicts as expected. The review also found the two conditions "a valid code in between" and "day 15", which
  the expectation did not have before.
- `second`: all verdicts as expected, and the evidence names both the test and the line in the helper.
- The files of the project were the same before and after.

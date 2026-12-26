# Review of assertions

A test can pass, run the right code and still check the wrong outcome. The skill `/specknit-review-tests` looks for that in
Claude Code:

```text
/specknit-review-tests --feature auth
/specknit-review-tests --requirement auth/fr-001
/specknit-review-tests --base origin/main
```

It starts a reviewer with a fresh context, which gets the scope and not the story of the change. The reviewer first splits
each requirement into conditions, then looks for their assertions in all linked tests and their helpers, and opens the
production code last. For a lockout after three invalid codes, whose test only looks for an alert, it reports (shortened):

| Condition | Verdict | Evidence | Smallest useful check |
|---|---|---|---|
| The third invalid code disables the input | missing | tests/otp.rs:15 checks a message. The first invalid code already sets it | the input is disabled after the third code |
| At 60 seconds the input is available again | missing | none | the input is enabled at 60 seconds |

- A condition is `covered`, `partial`, `missing`, `contradictory` or `inconclusive`. Tests that check different parts add up.
  A helper that cannot be read never counts as coverage. What the spec leaves open is listed as a question.
- With `--base`, changed tests count also if their requirement did not change.
- It changes no files and runs no tests. The last test results and **Reviewed** are shown apart, and `trace` and `verify`
  do not know about it. `/specknit-converge` turns the gaps into tasks if the report is in its conversation.
- If no fresh reviewer can be started, the report says so.
- It is the opinion of a model. Two runs can differ, and it uses tokens. The CLI itself calls no model.

[`tests/fixtures/test-review`](../../tests/fixtures/test-review) is a project to try it on, with the expected findings.

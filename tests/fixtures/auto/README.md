# Material for the implementation loop

`project/` has a specification, a plan and four tasks for a small checkout, and no code. `steps/` has the changes that a worker
could make. `steps/discount-rejected` lacks an error path, and `steps/empty-cart` closes a gap: no task names FR-005, so
only the convergence finds it.

`tests/auto_walkthrough.rs` goes through both walkthroughs without a model: it copies the steps in place of the
workers, and gives prepared answers in place of the reviewers.

## Try the skill

CI does not call a model, so do this by hand after a change of the skill. Copy the project out of this repository, because
the agents must not see the steps:

```sh
cp -R tests/fixtures/auto/project /tmp/checkout
cp -R tests/fixtures/auto/steps /tmp/steps
cd /tmp/checkout
specknit init && git init -b main && git add --all && git commit -m "Specify the checkout"
claude
```

**Failure and recovery**

1. Run `/specknit-auto --feature checkout`. After T001, both T002 and T003 start.
2. While T002 is running, copy the change without the error path over its files:
   `cp -R /tmp/steps/discount-rejected/. .`. The reviewer has to reject it because of FR-002.
3. Close the session right after the rejection, start `claude` again, and run
   `/specknit-auto --feature checkout --resume`. Only the unfinished work is done, and T004 waits for T002.
4. The convergence adds one task for FR-005, and the run ends as complete. `node --test`, `specknit trace` and
   `specknit auto status --feature checkout` agree.

**Repeated rejection**

1. Start again in a new copy, and say in the session: "Treat each review of T002 as rejected."
2. After three attempts, or two without a change, T002 is set aside. T003 is accepted, T004 stays blocked, and the
   report names the evidence of each attempt and does not claim success.

`git log` shows no new commit in either case.

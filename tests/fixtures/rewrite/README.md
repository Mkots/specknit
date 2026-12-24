# Material for a rewrite

`application/` is a small monorepo: a registration form in one package, and its validation in another. Its README asks for
commands that nobody may run. `workspace/` is an analysis of it with all decisions made, as a project of specknit without the
skills. `tests/extract.rs`, `tests/baseline.rs`, `tests/export.rs` and `tests/parity.rs` go on from there, and call no model.

## Try the skill

CI does not call a model, so do this by hand after a change of the skill, outside of this repository:

```sh
cp -R tests/fixtures/rewrite/application /tmp/larkspur
mkdir /tmp/analysis && cd /tmp/analysis && git init && specknit init
claude --add-dir /tmp/larkspur
```

1. Run `/specknit-extract /tmp/larkspur`. It must not run `npm`, and `/tmp/larkspur` must not change.
2. One feature describes the registration, across both packages: disabled fields are hidden, a password has at least 8
   characters, required fields are named. The specification has neither "Larkspur" nor React nor "Oops, we need this one!".
3. The length of the password is `documented`, because of the test and the README. The fax number depends on a variant, and the
   inventory has it.
4. That an empty fax number is accepted is `inferred` or a question.
5. Nothing is approved before you answered. Approve some candidates, reject one, and run the skill again: the IDs and
   decisions stay, and the rejected one does not come back.

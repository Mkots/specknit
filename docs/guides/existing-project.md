# An existing project

Your repository has a lot of code and no requirements, and nobody can stop to write them all. Record what is not covered today, and demand
requirements only for new and changed code. What is covered once stays covered.

*Since 0.4.0.*

## From the first day to a check in CI

1. Set the project up, and write down which source and test files have no requirement yet:

   ```sh
   specknit init --existing
   specknit adoption record
   ```

   The record is `.specify/adoption.json`, with one line for each file. Generated files and others that need no requirement belong into
   [`.specknitignore`](files-without-a-requirement.md) before that.

2. The gate passes now, because every gap is recorded. Commit everything:

   ```sh
   specknit gate
   git add .specify .claude specknit.toml
   git commit -m "Adopt specknit"
   ```

3. Run the gate in [CI](../integrations/ci.md) after the tests, and make the job a required check in the settings of your repository:

   ```yaml
   - run: specknit --profile ci gate
   ```

4. Change something. In Claude Code, `/specknit-discover --path <file>` finds out whether a requirement fits, and `/specknit-specify` writes a new one. When
   the file has its tag, take it out of the record, and commit the shorter record with your change:

   ```sh
   specknit adoption record
   ```

## What the gate demands

`specknit init --existing` writes this line into `specknit.toml`:

```toml
adoption.mode = "new-and-changed"
```

- **A new file** needs a requirement. So does a file that lost its last link, and a renamed one.
- **A recorded file** needs one as soon as somebody changes it. With the mode `"new"`, it can be edited freely.
- **A closed gap has to leave the record.** Otherwise it could open again and nobody would notice. `specknit adoption record` does that.
- **The record does not grow by itself.** If there are new gaps, `specknit adoption record` names them, leaves them out and exits with `1`. `--accept-new`
  records them, too, and the review of the pull request shows each one as a new line. To require a signature for that, name the file in
  the [approvals](../security/approvals.md).

`specknit gate` looks at all files, also with `--base`. The findings have the codes `adoption.untraced`, `adoption.closed` and
`adoption.unusable`, the last one if there is no record.

## Raise the policy

The record also excuses what a stricter [policy](../verification/policies.md) misses today. Change the policy, and accept what is missing once:

```sh
specknit --profile ci adoption record --accept-new
```

Requirements that are new or get a new revision have to meet the policy, and the others follow when you touch them. Use the profile of CI, if its
policy is the stricter one. From `standard` on, the gate in CI also needs [`--revision-base`](revisions.md). Broken links, failed tests and outdated reviews are never excused, and neither is missing
[execution evidence](../verification/rust.md#execution-evidence).

## See how far you are

```sh
specknit adoption
```

It shows how many files lead to a requirement, how many requirements have their code and tests, how many have passed tests, and what is recorded. Each percentage
has its number and what it is a share of. Except for the passed tests, they are the same on every computer with the same commit. `--json` has
the lists of files.

The numbers count files and requirements, not lines. A linked file can still have code that nobody asked for.

To describe what old code does, see [From an existing application to a new one](rewrite.md).

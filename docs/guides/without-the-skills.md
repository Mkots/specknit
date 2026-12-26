# Without the skills

The checks of specknit need no skills, no Claude Code and no `specknit init`. Write the requirements by hand or with another tool, and let
specknit compare them with the code and the tests.

## What you write

A requirement in a Markdown file below `specs/`, with an ID and a line that says what it needs:

```markdown
# Greeting

## Greet by name

`req:greeting/by-name#1`

The page MUST greet the visitor by name.

Needs: impl, test
```

The code, with the same ID in a comment:

```ts
// src/greeting.ts
// [impl:greeting/by-name#1]
export const greeting = (name: string) => `Hello, ${name}!`;
```

And its test:

```ts
// src/greeting.test.ts
import { expect, test } from 'vitest';
import { greeting } from './greeting';

// [test:greeting/by-name#1]
test('greets by name', () => {
  expect(greeting('Ada')).toBe('Hello, Ada!');
});
```

The directory and the names are up to you. [Requirements and tags](../concepts/requirements.md) has the rules for IDs.

## What you run

```sh
specknit lint    # is each ID written correctly?
specknit trace   # does each requirement have its code and its test?
```

For the results of the tests, add the reporter to [Vitest or Playwright](../verification/vitest-and-playwright.md), or the settings to
[nextest](../verification/rust.md) in a Rust project. For another runner, you can [write a reporter](writing-a-reporter.md). Run your tests, and then:

```sh
specknit gate    # and did the tests pass, for the code as it is now?
```

When the meaning of the requirement changes, raise `#1` to `#2` in its document. `specknit trace` and `specknit gate` fail until the code and
the test were adapted and carry the new number. `specknit verify` looks at the results of
the tests alone.

## What is different

- **An agent of your choice can write the code.** It has to put the tags into it. Tell it so in the file with its instructions. Skills
  exist for Claude Code only.
- **All commands of the area [Core](../reference/commands.md#core) work,** for example `query`, `impact` and `matrix`. `specknit check` expects the files
  of `specknit init`, and reports that they are missing.
- **[Policies](../verification/policies.md) and [CI](../integrations/ci.md) are the same.** The settings are in `specknit.toml`, which you can write by hand
  as well.

To use the skills later, run `specknit init`. It overwrites none of your files.

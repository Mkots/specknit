# Tagging Vitest and Playwright

Tag the few places where a requirement is met or checked, and leave shared test code without tags. This page shows where the line is in a project with Page Objects and fixtures.

## Where tags go

| Place | Tag it? |
|---|---|
| The function, component or route where the behaviour starts | Yes, `impl` |
| The Vitest test or `describe` that checks the rule | Yes, `test` |
| The Playwright scenario in `*.spec.ts` that shows the outcome to a user | Yes, if the requirement [asks for it](#one-requirement-several-tests) |
| Page Objects, fixtures, hooks, setup files | No |
| Mocks, factories, test data | No |
| Small helpers and further unit tests of the same rule | No |

Each ID is tagged **once in the whole project**. If a requirement touches an API client, a store and three components, only the main entry point gets the tag. A second tag with the same ID, for example in a copied test, is a `duplicate` defect in `specknit trace`.

One test or function can carry tags of several requirements, each on its own line.

## One requirement, several tests

To ask for a unit test and a browser test, name the second one in the requirement:

```markdown
#### FR-001: Pay by card

`req:checkout/fr-001#1`

The shop MUST accept a payment by card.

Needs: impl, test, test:checkout/fr-001-page
```

```ts
// pay.test.ts, Vitest
// [test:checkout/fr-001#1]
describe('payment by card', () => {
  test.each([1, 2])('accepts %d', (amount) => {
    expect(pay(amount)).toBe(true);
  });
});
```

```ts
// checkout.spec.ts, Playwright
import { expect, test } from '../fixtures/test';

// [test:checkout/fr-001-page#1]
test('pays by card', async ({ checkout, page }) => {
  await checkout.pay('4242');
  await expect(page.getByText('Paid')).toBeVisible();
});
```

- A tag in front of a `describe` stands for all tests in it. A tag in front of `test.each` stands for all rows. All of them have to pass.
- If the rows of a table check different requirements, make one table for each requirement. Otherwise a failed row counts against all of them.
- Ask for a browser test only where the outcome in the browser matters. Rules and calculations are cheaper to check in Vitest.

## Page Objects and fixtures

A Page Object serves many requirements and implements none of them. An `impl` tag there would claim that the product does something because a test helper does. It would also hide changes: a file with an `impl` tag is treated as code under test, so [recorded reviews](../verification/scenarios.md#reviews-of-scenarios) stop watching it.

Without tags, they are still followed. specknit reads the imports of the tagged tests, so when `checkout-page.ts` changes:

| Command | What happens |
|---|---|
| `trace` | Nothing. No tag has to change |
| `impact` | Lists the file as one without a link, whose effect is unknown |
| `gate --base` | Evaluates the requirements whose tests use the file, and names the way: `checkout.spec.ts → fixtures/test.ts → checkout-page.ts` |
| `scenarios` | A recorded review becomes `stale` if its test uses the part that changed |

So a change in a widely used Page Object can select many requirements in `gate --base`. That is intended: their tests have to run again, but nobody has to edit tags.

`specknit untraced` lists these files, because no requirement asks for them. Say once that this is fine, in `.specknitignore`:

```gitignore
# .specknitignore
/e2e/pages/
/e2e/fixtures/
/test/factories/
```

This applies to `untraced` only. The other commands still follow the files.

## When to raise a revision

Only when the **meaning** of the requirement changes.

| Change | Revision |
|---|---|
| A locator, a `testId` or the layout | Stays |
| A refactoring of code, a helper or a Page Object | Stays |
| A typo or clearer wording in the requirement | Stays |
| The shop now accepts a payment by card only from $10 | Raise it in the spec |

After a raise, `trace` lists the tags of the old revision. For each one, compare the code or the test with the new text, change it where needed, and only then update the tag. Updating the number alone makes the trace green and worthless.

If one raise touches much that did not change in meaning, the requirement is too broad. "Checkout works" is several requirements: payment accepted, card declined, empty cart. Split it, and a change stays in its part.

## What a green trace does not say

A tag proves that a test exists. That it passed and checks the right thing are separate questions, above all for tests that an agent wrote:

- [`specknit verify`](../verification/vitest-and-playwright.md): did the tagged tests pass?
- [`/specknit-review-tests`](../verification/review-of-assertions.md): do the assertions check what the requirement says?
- [`specknit scenarios approve`](../verification/scenarios.md#reviews-of-scenarios): a person looked at the test, and the review expires when the test or a helper changes.

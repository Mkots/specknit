import { expect, test } from "vitest";
import { page } from "./index.ts";

// The shared package has a file with this path and tests with these names, too.

// [test:greeting/fr-001-page#1]
test("greets by name", () => {
  expect(page("/?name=Ada")).toContain("<h1>Hello, Ada!</h1>");
});

test("greets without a name", () => {
  expect(page("/")).toContain("<h1>Hello, world!</h1>");
});

// [test:escaping/fr-001#1]
test("shows markup in a name as text", () => {
  expect(page("/?name=<b>")).toContain("<h1>Hello, &lt;b&gt;!</h1>");
});

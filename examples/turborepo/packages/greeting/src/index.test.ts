import { expect, test } from "vitest";
import { greeting } from "./index.ts";

// [test:greeting/fr-001#1]
test("greets by name", () => {
  expect(greeting(" Ada ")).toBe("Hello, Ada!");
});

// [test:greeting/fr-002#1]
test("greets without a name", () => {
  expect(greeting("")).toBe("Hello, world!");
});

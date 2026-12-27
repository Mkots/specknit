import { expect, test } from "vitest";
import { page } from "../src/index.ts";

// Without a tag: it proves no requirement, and has to pass all the same.
test("sends a whole HTML document", () => {
  expect(page("/")).toMatch(/^<!doctype html><title>[^<]+<\/title>/);
});

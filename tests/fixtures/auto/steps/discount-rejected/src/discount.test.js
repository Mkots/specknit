import assert from "node:assert/strict";
import { test } from "node:test";
import { discount } from "./discount.js";

// [test:checkout/fr-002#1]
test("a discount is rounded down", () => {
  assert.equal(discount(1000, 25), 750);
  assert.equal(discount(999, 50), 499);
});

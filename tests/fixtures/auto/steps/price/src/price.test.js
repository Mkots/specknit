import assert from "node:assert/strict";
import { test } from "node:test";
import { parsePrice } from "./price.js";

// [test:checkout/fr-001#1]
test("prices become cents, and anything else is refused", () => {
  assert.equal(parsePrice("12.50"), 1250);
  assert.equal(parsePrice("0.05"), 5);
  for (const text of ["", "12", "12.5", "-1.00", "1,50"]) {
    assert.throws(() => parsePrice(text), RangeError);
  }
});

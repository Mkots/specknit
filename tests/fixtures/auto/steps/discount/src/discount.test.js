import assert from "node:assert/strict";
import { test } from "node:test";
import { discount } from "./discount.js";

// [test:checkout/fr-002#1]
test("a discount is rounded down, and only from 0 to 100 percent", () => {
  assert.equal(discount(1000, 25), 750);
  assert.equal(discount(999, 50), 499);
  assert.equal(discount(999, 0), 999);
  assert.equal(discount(999, 100), 0);
  for (const percent of [-1, 101, Number.NaN]) {
    assert.throws(() => discount(1000, percent), RangeError);
  }
});

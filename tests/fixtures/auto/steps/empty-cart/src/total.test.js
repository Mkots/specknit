import assert from "node:assert/strict";
import { test } from "node:test";
import { total } from "./total.js";

// [test:checkout/fr-004#1]
test("the total has the discount and then the shipping", () => {
  assert.equal(total(["10.00", "5.00"], 10), 1350 + 490);
  assert.equal(total(["50.00"], 0), 5000);
  assert.equal(total(["50.00"], 1), 4950 + 490);
  assert.throws(() => total(["free"], 0), RangeError);
  assert.throws(() => total(["1.00"], 101), RangeError);
});

// [test:checkout/fr-005#1]
test("an empty cart costs nothing", () => {
  assert.equal(total([], 0), 0);
  assert.throws(() => total([], 101), RangeError);
});

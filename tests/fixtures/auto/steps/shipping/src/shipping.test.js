import assert from "node:assert/strict";
import { test } from "node:test";
import { shipping } from "./shipping.js";

// [test:checkout/fr-003#1]
test("shipping is free from 50.00 on", () => {
  assert.equal(shipping(4999), 490);
  assert.equal(shipping(5000), 0);
});

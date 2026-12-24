import { discount } from "./discount.js";
import { parsePrice } from "./price.js";
import { shipping } from "./shipping.js";

// [impl:checkout/fr-004#1]
export function total(prices, percent) {
  const sum = prices.map(parsePrice).reduce((a, b) => a + b, 0);
  const discounted = discount(sum, percent);
  return discounted + shipping(discounted);
}

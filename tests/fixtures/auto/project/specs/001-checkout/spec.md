# Feature Specification: Checkout

All amounts are whole cents.

### FR-001: Prices

`req:checkout/fr-001#1`

`parsePrice` MUST turn a text such as `12.50` into cents. Any other text MUST be refused with a `RangeError`.

Needs: impl, test

### FR-002: Discount

`req:checkout/fr-002#1`

`discount` MUST lower an amount by a whole percentage, rounded down to whole cents. One below 0 or above 100 MUST be
refused with a `RangeError`.

Needs: impl, test

### FR-003: Shipping

`req:checkout/fr-003#1`

`shipping` MUST be 490 for an amount below 5000, and 0 from 5000 on.

Needs: impl, test

### FR-004: Total

`req:checkout/fr-004#1`

`total` MUST take the prices as texts and a percentage, and return the discounted sum with shipping. The shipping follows
from the discounted sum. A refused price or percentage MUST reach the caller.

Needs: impl, test

### FR-005: Empty cart

`req:checkout/fr-005#1`

The `total` of an empty cart MUST be 0, without shipping.

Needs: impl, test

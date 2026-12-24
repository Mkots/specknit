# Feature Specification: Shop

### FR-001: Order number

`req:shop/fr-001#1`

An order MUST get a number that no earlier order has.

Needs: impl, test

### FR-002: Free shipping

`req:shop/fr-002#1`

An order of 50.00 or more MUST ship for free.

Needs: impl, test

### FR-003: Expired coupon

`req:shop/fr-003#1`

A coupon MUST be refused after its last day.

Needs: impl, test

### FR-004: Tax

`req:shop/fr-004#1`

The tax MUST be 19 percent of the net price.

Needs: impl, test

### FR-005: Delete an address

`req:shop/fr-005#1`

Deleting a saved address MUST remove it from the address book.

Needs: impl, test

### FR-006: Return period

`req:shop/fr-006#1`

A return MUST be accepted up to and including day 14 after the delivery.

Needs: impl, test

### FR-007: Quantity

`req:shop/fr-007#1`

The cart MUST accept a quantity from 1 to 10. It MUST refuse any other quantity and keep the one it had.

Needs: impl, test, test:shop/fr-007-limits

### FR-008: Receipt

`req:shop/fr-008#1`

The receipt page MUST show the number and the total of the order.

Needs: impl, test

### FR-009: Declined payment

`req:shop/fr-009#1`

When the payment is declined, no order MUST be placed. The cart MUST be treated appropriately.

Needs: impl, test

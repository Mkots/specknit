import { expect, test } from '@playwright/test'
import { checkout } from '../src/shop'

test.describe('checkout', () => {
  // [test:shop/fr-003#1]
  test('places an order', ({}, info) => {
    expect(checkout(info.project.name)).toContain('ordered')
  })
})

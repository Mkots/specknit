import { describe, expect, it } from 'vitest'
import { total } from '../src/total'

// [test:shop/fr-001#1]
describe('total', () => {
  it('adds the prices', () => {
    expect(total([1, 2])).toBe(3)
  })

  it('is zero without items', () => {
    expect(total([])).toBe(0)
  })
})

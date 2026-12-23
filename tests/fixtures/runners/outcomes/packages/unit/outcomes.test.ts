import { describe, expect, it, test } from 'vitest'

// [test:unit/passed#1]
test('passed', () => {})

// [test:unit/failed#1]
test('failed', () => {
  expect(1).toBe(2)
})

// [test:unit/skipped#1]
test.skip('skipped', () => {})

// [test:unit/todo#1]
test.todo('todo')

let attempts = 0
// [test:unit/flaky#1]
test('flaky', { retry: 2 }, () => {
  attempts += 1
  expect(attempts).toBe(2)
})

// [test:unit/retried#1]
test('failed every time', { retry: 1 }, () => {
  expect(1).toBe(2)
})

// [test:unit/expected#1]
test.fails('expected to fail', () => {
  expect(1).toBe(2)
})

// [test:unit/suite#1]
describe('suite', () => {
  describe('with "quotes"', () => {
    // [test:unit/nested#1]
    it('and  \'more\' \u{1F980}', () => {})
  })

  it('fails', () => {
    expect(1).toBe(2)
  })
})

// [test:unit/generated#1]
test.each([1, 2])('case %i', () => {})

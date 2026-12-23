import { expect, test } from '@playwright/test'

// [test:e2e/passed#1]
test('passed', () => {})

// [test:e2e/failed#1]
test('failed', () => {
  expect(1).toBe(2)
})

// [test:e2e/mobile#1]
test('fails on mobile', ({}, info) => {
  expect(info.project.name).toBe('desktop')
})

// [test:e2e/skipped#1]
test.skip('skipped', () => {})

// [test:e2e/partly#1]
test('skipped on mobile', ({}, info) => {
  test.skip(info.project.name === 'mobile', 'not on phones')
})

// [test:e2e/flaky#1]
test('flaky', ({}, info) => {
  expect(info.retry).toBe(1)
})

// [test:e2e/expected#1]
test.fail('expected to fail', () => {
  expect(1).toBe(2)
})

test.describe('suite', () => {
  test.describe(() => {
    // [test:e2e/nested#1]
    test('in a suite without a title', () => {})
  })
})

test.describe.serial('serial', () => {
  test('first', () => {
    expect(1).toBe(2)
  })

  // [test:e2e/stopped#1]
  test('second', () => {})
})

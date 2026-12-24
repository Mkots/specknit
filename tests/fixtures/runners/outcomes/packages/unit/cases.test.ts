import { afterAll, describe, expect, it, test } from 'vitest'

// [test:unit/rows#1]
test.each([1, 2, 3])('row %i', () => {})

// [test:unit/bad-row#1]
test.each([
  ['one', 1],
  ['two', 3],
])('row %s', (_, value) => {
  expect(value).toBe(1)
})

// [test:unit/no-rows#1]
test.each([])('nothing %i', () => {})

// [test:unit/loop#1]
for (const name of ['a', 'b']) {
  test(`in a loop ${name}`, () => {})
}

const title = ['computed', 'title'].join(' ')
/* ü🦀 */ test(title, () => {}) // [test:unit/computed#1]

// [test:unit/suites#1]
describe.each(['left', 'right'])('%s', (side) => {
  // [test:unit/inside#1]
  it('is not right', () => {
    expect(side).toBe('left')
  })
})

// Vitest reports a wrong line for these.
// [test:unit/table#1]
test.each`
  a    | b
  ${1} | ${2}
`('table $a', () => {})

function shared(name: string) {
  // [test:unit/function#1]
  test(`shared ${name}`, () => {})
}
// [test:unit/helper#1]
describe('with a helper', () => {
  shared('one')
  it('own', () => {})
})
shared('two')

// [test:unit/hook#1]
describe('with a hook', () => {
  it('passes', () => {})

  afterAll(() => {
    throw new Error('the hook failed')
  })
})

// [test:unit/twice#1]
test('the same title', () => {})
test('the same title', () => {
  expect(1).toBe(2)
})

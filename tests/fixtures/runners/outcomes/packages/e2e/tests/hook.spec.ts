import { test } from '@playwright/test'

// [test:e2e/before-the-hook#1]
test('ran before the hook', () => {})

test('ran last', () => {})

test.afterAll(({}, info) => {
  if (info.project.name === 'mobile') throw new Error('the hook failed')
})

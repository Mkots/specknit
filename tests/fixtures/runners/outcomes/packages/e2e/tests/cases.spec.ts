import { expect, test } from '@playwright/test'

// [test:e2e/loop#1]
for (const page of ['cart', 'orders']) {
  test(`shows ${page}`, ({}, info) => {
    expect(info.project.name + page).not.toBe('mobileorders')
  })
}

// [test:e2e/title#1]
test(['a', 'computed', 'title'].join(' '), () => {})

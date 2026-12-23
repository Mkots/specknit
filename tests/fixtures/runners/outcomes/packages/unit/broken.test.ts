import { test } from 'vitest'

throw new Error('this file cannot be loaded')

// [test:unit/absent#1]
test('absent', () => {})

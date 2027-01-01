import { describe, run, squawk } from './squawk.mjs';

// [test:migrations/fr-001#1]
describe('An index is created without blocking writes', () => {
  squawk({
    rule: 'require-concurrent-index-creation',
    directory: 'migrations',
    violation: 'CREATE INDEX orders_by_customer ON orders (customer_id);',
  });
});

run({ sourceId: 'migrations' });

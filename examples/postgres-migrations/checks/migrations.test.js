import { spawnSync } from 'node:child_process';
import { globSync, readFileSync } from 'node:fs';
import { describe, expect, test } from 'vitest';

const RULE = 'require-concurrent-index-creation';

/** Where `sql` breaks the rule. Throws unless Squawk gives an answer. */
function violations(sql, file) {
  // A comment can switch off a rule, and the output of Squawk does not say so.
  const input = sql.replaceAll('squawk-ignore', 'squawk_ignore');
  // Squawk gets the content, so that no setting can exclude the path.
  const options = ['--config', 'checks/squawk.toml', '--reporter', 'json', '--stdin-filepath', file];
  const { error, stdout, stderr } = spawnSync('node_modules/.bin/squawk', options, { input, encoding: 'utf8' });
  if (error) throw error;
  // The exit code 1 means violations or a failure, and only violations come as JSON.
  if (!stdout.startsWith('[')) throw new Error(`Squawk gave no result for ${file}: ${stderr || stdout}`);
  // After a syntax error, Squawk may have missed the rest of the file.
  const found = JSON.parse(stdout).filter(({ rule_name }) => [RULE, 'syntax-error'].includes(rule_name));
  return found.map(({ line, message }) => `${file}:${line + 1} ${message}`);
}

// [test:migrations/fr-001#1]
describe('An index is created without blocking writes', () => {
  test('the rule is on', () => {
    expect(violations('CREATE INDEX by_customer ON orders (customer_id);', 'sample.sql')).toHaveLength(1);
  });

  test('no migration breaks it', () => {
    const files = globSync('migrations/**/*.sql').sort();
    expect(files).not.toHaveLength(0);
    expect(files.flatMap((file) => violations(readFileSync(file, 'utf8'), file))).toEqual([]);
  });
});

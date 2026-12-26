#!/usr/bin/env node
// Check the tarballs from scripts/tasks/reporters-pack.sh.
// Usage: npm/verify-reporters.mjs OUT

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { tarball, version } from './targets.mjs';

const out = process.argv[2];
const tar = (...args) => execFileSync('tar', args, { encoding: 'utf8' });

// The version of Cargo.toml, and all that npm needs. [impl:reporters/fr-018#1]
for (const name of ['@mkots/specknit-vitest', '@mkots/specknit-playwright', '@mkots/specknit-reporter-sdk']) {
  const path = join(out, tarball(name));
  const files = ['LICENSE', 'README.md', 'dist/index.d.mts', 'dist/index.mjs', 'package.json'];
  assert.deepEqual(tar('-tzf', path).trim().split('\n').sort(), files.map((file) => `package/${file}`).sort());

  const manifest = JSON.parse(tar('-xzOf', path, 'package/package.json'));
  assert.equal(manifest.name, name);
  assert.equal(manifest.version, version);
  assert.equal(manifest.license, 'MIT');
  // npm compares it with the repository that publishes
  assert.equal(manifest.repository.url, 'git+https://github.com/Mkots/specknit.git');
  assert.equal(manifest.dependencies, undefined, 'what a package uses has to be bundled');
  for (const hook of ['preinstall', 'install', 'postinstall']) assert.equal(manifest.scripts?.[hook], undefined);
  console.log(`checked ${name}`);
}

#!/usr/bin/env node
'use strict';

// Runs the binary from the platform package that npm or pnpm installed as an
// optional dependency. It downloads nothing. Exit code 2 means "could not run",
// as for specknit itself.

const { spawnSync } = require('node:child_process');
const { constants } = require('node:os');

const platformPackage = `@mkots/specknit-${process.platform}-${process.arch}`;

// [impl:npm/fr-004#1]
function fail(lines) {
  console.error(lines.join('\n'));
  process.exit(2);
}

let binary;
try {
  binary = require.resolve(`${platformPackage}/bin/specknit`);
} catch {
  fail([
    `specknit: no executable for ${process.platform}-${process.arch} is installed.`,
    '',
    'The npm package supports:',
    '  - Linux x86-64 with glibc 2.34 or newer',
    '  - macOS 11 or newer, Intel and Apple Silicon',
    '',
    'On one of these, optional dependencies were probably left out. Reinstall',
    'specknit without --omit=optional or --no-optional.',
    'Static binaries for Alpine and Linux ARM64, and how to build specknit:',
    'https://mkots.github.io/specknit/docs/getting-started/installation/',
  ]);
}

// [impl:npm/fr-003#1]
const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
if (result.error) {
  fail([`specknit: cannot run ${binary}: ${result.error.message}`]);
}
if (result.signal) {
  // End the same way, so that the caller sees the signal.
  process.kill(process.pid, result.signal);
  // Node ignores some signals. A shell reports those as 128 + number.
  process.exit(128 + constants.signals[result.signal]);
}
process.exit(result.status);

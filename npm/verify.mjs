#!/usr/bin/env node
// Check the tarballs from npm/build.mjs, without running them. Linux has the
// program `readelf` that it needs.
// Usage: npm/verify.mjs OUT ARCHIVES [--all]

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { targets, tarball, version } from './targets.mjs';

const [out, archives] = process.argv.slice(2, 4);
const all = process.argv.includes('--all');
const scratch = mkdtempSync(join(tmpdir(), 'specknit-npm-'));

const tar = (...args) => execFileSync('tar', args, { maxBuffer: 1024 ** 3 });
const newer = (a, b) => a.localeCompare(b, 'en', { numeric: true }) > 0;

function checkElf(binary, target) {
  assert.equal(binary.toString('latin1', 0, 4), '\x7fELF', 'not an ELF file');
  assert.equal(binary[4], 2, 'not a 64-bit file');
  assert.equal(binary.readUInt16LE(18), 62, 'not for x86-64');

  const file = join(scratch, 'specknit');
  writeFileSync(file, binary);
  const readelf = (option) => execFileSync('readelf', ['--wide', option, file], { encoding: 'utf8' });
  assert.match(readelf('--program-headers'), /interpreter: \/lib64\/ld-linux-x86-64\.so\.2\]/, 'not linked to glibc');
  // This includes weak versions: without them the loader prints a warning on each start.
  const required = [...readelf('--version-info').matchAll(/Name: GLIBC_([\d.]+) /g)];
  assert.notEqual(required.length, 0, 'found no version of glibc');
  for (const [, needed] of required) {
    assert(!newer(needed, target.minimum), `needs glibc ${needed}, but ${target.minimum} is documented`);
  }
}

function checkMachO(binary, target) {
  assert.equal(binary.readUInt32LE(0), 0xfeedfacf, 'not a 64-bit Mach-O file');
  assert.equal(binary.readUInt32LE(4), { x64: 0x01000007, arm64: 0x0100000c }[target.cpu], 'wrong architecture');
  assert.equal(binary.readUInt32LE(12), 2, 'not an executable');

  let minimum;
  let signed = false;
  let at = 32;
  for (let left = binary.readUInt32LE(16); left > 0; left--) {
    const command = binary.readUInt32LE(at);
    // LC_BUILD_VERSION has the platform first, the older LC_VERSION_MIN_MACOSX has not
    if (command === 0x32) minimum = binary.readUInt32LE(at + 12);
    if (command === 0x24) minimum = binary.readUInt32LE(at + 8);
    if (command === 0x1d) signed = true;
    at += binary.readUInt32LE(at + 4);
  }
  assert(minimum, 'names no minimum version of macOS');
  const needed = `${minimum >> 16}.${(minimum >> 8) & 0xff}`;
  assert(!newer(needed, target.minimum), `needs macOS ${needed}, but ${target.minimum} is documented`);
  // Apple Silicon runs no executable without at least an ad-hoc signature.
  if (target.cpu === 'arm64') assert(signed, 'not signed');
}

/** Check what all packages have in common, and return the manifest. */
function checkPackage(name, executable) {
  const path = join(out, tarball(name));
  const entries = tar('-tvzf', path)
    .toString()
    .trim()
    .split('\n')
    .map((line) => line.split(/\s+/));
  assert.deepEqual(
    entries.map((entry) => entry.at(-1)).sort(),
    ['LICENSE', 'LICENSE-spec-kit', 'README.md', executable, 'package.json'].map((file) => `package/${file}`).sort(),
  );
  assert.equal(entries.find((entry) => entry.at(-1) === `package/${executable}`)[0], '-rwxr-xr-x');

  const manifest = JSON.parse(tar('-xzOf', path, 'package/package.json'));
  assert.equal(manifest.name, name);
  assert.equal(manifest.version, version);
  assert.equal(manifest.license, 'MIT');
  // npm compares it with the repository that publishes
  assert.equal(manifest.repository.url, 'git+https://github.com/Mkots/specknit.git');
  assert.equal(manifest.scripts, undefined);
  return manifest;
}

// [impl:npm/fr-005#1]
try {
  for (const target of targets) {
    const path = join(out, tarball(target.package));
    if (!all && !existsSync(path)) {
      console.log(`skipped ${target.package}: no archive`);
      continue;
    }
    const manifest = checkPackage(target.package, 'bin/specknit');
    assert.deepEqual(manifest.os, [target.os]);
    assert.deepEqual(manifest.cpu, [target.cpu]);
    assert.deepEqual(manifest.libc, target.libc && [target.libc]);

    const binary = tar('-xzOf', path, 'package/bin/specknit');
    const name = `specknit-v${version}-${target.rust}`;
    const released = tar('-xzOf', join(archives, `${name}.tar.gz`), `${name}/specknit`);
    assert(binary.equals(released), 'not the executable of the release archive');
    (target.os === 'linux' ? checkElf : checkMachO)(binary, target);
    console.log(`checked ${target.package}`);
  }

  const launcher = checkPackage('specknit', 'bin/specknit.js');
  assert.deepEqual(launcher.bin, { specknit: 'bin/specknit.js' });
  assert.deepEqual(
    launcher.optionalDependencies,
    Object.fromEntries(targets.map((target) => [target.package, version])),
  );
  console.log('checked specknit');
} finally {
  rmSync(scratch, { recursive: true });
}

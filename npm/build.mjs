#!/usr/bin/env node
// Put the executables of the release archives into npm packages.
// Usage: npm/build.mjs ARCHIVES OUT [--all]
//
// ARCHIVES has the results of scripts/package.sh. Without --all, a platform
// without an archive gets a manifest and no tarball, so that a pull request can
// test the Linux package. A release uses --all.

import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { targets, version } from './targets.mjs';

const [archives, out] = process.argv.slice(2, 4).map((path) => resolve(path));
const all = process.argv.includes('--all');
const root = fileURLToPath(new URL('..', import.meta.url));

// No `scripts`, so that an installation runs nothing. [impl:npm/fr-002#1]
const common = {
  version,
  license: 'MIT',
  repository: { type: 'git', url: 'git+https://github.com/Mkots/specknit.git' },
  homepage: 'https://github.com/Mkots/specknit#readme',
  bugs: 'https://github.com/Mkots/specknit/issues',
};

function writePackage(manifest, readme, fill) {
  const dir = join(out, 'packages', manifest.name);
  mkdirSync(join(dir, 'bin'), { recursive: true });
  writeFileSync(join(dir, 'package.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  writeFileSync(join(dir, 'README.md'), readme);
  copyFileSync(join(root, 'LICENSE'), join(dir, 'LICENSE'));
  copyFileSync(join(root, 'assets/templates/LICENSE-spec-kit'), join(dir, 'LICENSE-spec-kit'));
  if (fill(dir)) {
    execFileSync('npm', ['pack', '--ignore-scripts', '--silent', '--pack-destination', out], { cwd: dir });
  }
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// [impl:npm/fr-001#1]
for (const target of targets) {
  const name = `specknit-v${version}-${target.rust}`;
  const archive = join(archives, `${name}.tar.gz`);
  const found = existsSync(archive);
  if (!found && all) throw new Error(`${archive} is missing`);

  writePackage(
    {
      name: target.package,
      description: `The ${target.label} executable of specknit. Install the package specknit instead.`,
      ...common,
      files: ['bin/', 'LICENSE-spec-kit'],
      os: [target.os],
      cpu: [target.cpu],
      ...(target.libc && { libc: [target.libc] }),
      preferUnplugged: true,
    },
    `# ${target.package}\n\nThe ${target.label} executable of [specknit](https://www.npmjs.com/package/specknit), ` +
      'which installs this package by itself.\n',
    (dir) => {
      if (!found) return false;
      const binary = join(dir, 'bin/specknit');
      const options = { maxBuffer: 1024 ** 3 };
      writeFileSync(binary, execFileSync('tar', ['-xzOf', archive, `${name}/specknit`], options));
      chmodSync(binary, 0o755);
      return true;
    },
  );
}

writePackage(
  {
    name: 'specknit',
    description: 'Requirements verification for AI-assisted development',
    ...common,
    keywords: ['ai-agents', 'verification', 'spec-driven-development', 'requirements', 'traceability', 'flashtrace', 'cli'],
    bin: { specknit: 'bin/specknit.js' },
    files: ['bin/', 'LICENSE-spec-kit'],
    engines: { node: '>=18' },
    optionalDependencies: Object.fromEntries(targets.map((target) => [target.package, version])),
  },
  readFileSync(join(root, 'npm/launcher/README.md'), 'utf8'),
  (dir) => {
    const launcher = join(dir, 'bin/specknit.js');
    copyFileSync(join(root, 'npm/launcher/specknit.js'), launcher);
    chmodSync(launcher, 0o755);
    return true;
  },
);

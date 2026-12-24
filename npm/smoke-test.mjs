#!/usr/bin/env node
// Install specknit with npm and pnpm on Linux x86-64, and use it.
// Usage: npm/smoke-test.mjs OUT
//
// The packages come from a registry on this machine that has nothing else, so
// the package managers choose the platform as they will for a user.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { targets, tarball, version } from './targets.mjs';

const out = resolve(process.argv[2]);
const scratch = mkdtempSync(join(tmpdir(), 'specknit-npm-'));
const downloads = [];

const server = createServer((request, response) => {
  const path = decodeURIComponent(request.url.slice(1));
  if (path.startsWith('tarballs/')) {
    downloads.push(path.slice('tarballs/'.length));
    const file = join(out, downloads.at(-1));
    if (existsSync(file)) return response.end(readFileSync(file));
  }
  const manifest = join(out, 'packages', path, 'package.json');
  if (!existsSync(manifest)) {
    response.statusCode = 404;
    return response.end('{}');
  }
  const file = join(out, tarball(path));
  // A platform without an archive has no tarball. Nothing here may ask for it.
  const content = existsSync(file) ? readFileSync(file) : '';
  const dist = {
    tarball: `${registry}/tarballs/${tarball(path)}`,
    integrity: `sha512-${createHash('sha512').update(content).digest('base64')}`,
  };
  const old = '2020-01-01T00:00:00.000Z'; // pnpm waits before it installs a new version
  response.setHeader('content-type', 'application/json');
  response.end(
    JSON.stringify({
      name: path,
      'dist-tags': { latest: version },
      versions: { [version]: { ...JSON.parse(readFileSync(manifest)), dist } },
      time: { created: old, modified: old, [version]: old },
    }),
  );
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const registry = `http://127.0.0.1:${server.address().port}`;

/** Run a program without blocking the registry. */
function run(program, args, { code = 0, ...options } = {}) {
  return new Promise((done, failed) => {
    const child = spawn(program, args, { stdio: ['ignore', 'pipe', 'pipe'], ...options });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (data) => (stdout += data));
    child.stderr.on('data', (data) => (stderr += data));
    child.on('error', failed);
    child.on('close', (status) => {
      if (status === code) return done({ stdout, stderr });
      failed(new Error(`${program} ${args.join(' ')} exited with ${status} instead of ${code}\n${stdout}${stderr}`));
    });
  });
}

/** The environment with its own home, caches and global directory. */
function environment(name) {
  const home = join(scratch, name);
  mkdirSync(join(home, 'bin'), { recursive: true });
  writeFileSync(join(home, '.npmrc'), `registry=${registry}/\nprefix=${home}\n`);
  return {
    ...process.env,
    HOME: home,
    XDG_CACHE_HOME: join(home, 'cache'),
    XDG_CONFIG_HOME: join(home, 'config'),
    XDG_DATA_HOME: join(home, 'data'),
    XDG_STATE_HOME: join(home, 'state'),
    PNPM_HOME: home,
    npm_config_registry: `${registry}/`,
    npm_config_userconfig: join(home, '.npmrc'),
    npm_config_cache: join(home, 'npm-cache'),
    PATH: `${join(home, 'bin')}:${home}:${process.env.PATH}`,
  };
}

async function use(manager, env) {
  const linux = tarball('@mkots/specknit-linux-x64');
  assert.deepEqual(downloads.splice(0).sort(), [linux, tarball('specknit')].sort(), 'downloaded other packages');

  const { stdout: found } = await run('sh', ['-c', 'command -v specknit'], { env });
  assert(found.startsWith(env.HOME), `specknit is ${found}`);
  assert.equal((await run('specknit', ['--version'], { env })).stdout, `specknit ${version}\n`);

  const cwd = join(env.HOME, 'project with spaces');
  mkdirSync(cwd);
  await run('specknit', ['init'], { cwd, env });
  await run('specknit', ['feature', 'new', 'Password login', '--short-name', 'login'], { cwd, env });
  assert(existsSync(join(cwd, 'specs/001-login/spec.md')), 'an argument with a space was lost');
  // the new requirements have no code yet
  assert.match((await run('specknit', ['trace'], { cwd, env, code: 1 })).stdout, /req:login\/fr-001#1/);
  assert.notEqual((await run('specknit', ['--no-such-option'], { cwd, env, code: 2 })).stderr, '');
  console.log(`installed and used specknit with ${manager}`);
}

try {
  let env = environment('npm');
  await run('npm', ['install', '--global', '--ignore-scripts', 'specknit'], { env });
  await use('npm', env);

  env = environment('pnpm');
  await run('pnpm', ['add', '--global', '--ignore-scripts', 'specknit'], { env });
  await use('pnpm', env);

  env = environment('unsupported');
  await run('npm', ['install', '--global', '--libc=musl', 'specknit'], { env });
  assert.deepEqual(downloads.splice(0), [tarball('specknit')]);
  assert.match((await run('specknit', ['--version'], { env, code: 2 })).stderr, /supports:[^]*Linux x86-64[^]*macOS/);
  console.log('explained an unsupported platform');

  for (const target of targets.filter(({ os }) => os === 'darwin')) {
    if (!existsSync(join(out, tarball(target.package)))) continue;
    env = environment(target.package.replace('/', '-'));
    await run('npm', ['install', '--global', `--os=${target.os}`, `--cpu=${target.cpu}`, 'specknit'], { env });
    assert.deepEqual(downloads.splice(0).sort(), [tarball(target.package), tarball('specknit')].sort());
    console.log(`npm chose ${target.package} for ${target.label}`);
  }
} finally {
  server.close();
  rmSync(scratch, { recursive: true, force: true });
}

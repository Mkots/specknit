// The platforms of the npm package, and what their executables may need.
// npm/launcher/specknit.js and the READMEs state the same minimum versions.

import { readFileSync } from 'node:fs';

export const targets = [
  {
    rust: 'x86_64-unknown-linux-gnu',
    package: '@mkots/specknit-linux-x64',
    label: 'Linux x86-64 (glibc)',
    os: 'linux',
    cpu: 'x64',
    libc: 'glibc',
    minimum: '2.34',
  },
  {
    rust: 'x86_64-apple-darwin',
    package: '@mkots/specknit-darwin-x64',
    label: 'macOS Intel',
    os: 'darwin',
    cpu: 'x64',
    minimum: '11.0',
  },
  {
    rust: 'aarch64-apple-darwin',
    package: '@mkots/specknit-darwin-arm64',
    label: 'macOS Apple Silicon',
    os: 'darwin',
    cpu: 'arm64',
    minimum: '11.0',
  },
];

const cargo = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8');
export const version = cargo.match(/^version = "(.*)"$/m)[1];

/** The name that `npm pack` gives the tarball. */
export function tarball(name) {
  return `${name.replace('@', '').replace('/', '-')}-${version}.tgz`;
}

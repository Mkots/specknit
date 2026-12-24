import { defineConfig } from 'tsdown';

// Each package is one file, with what it uses of reporter-core.
export default defineConfig({
  cwd: process.cwd(),
  entry: 'src/index.ts',
  platform: 'node',
  target: 'node20',
  // `eager` also reads the types of reporter-core
  dts: { eager: true },
  deps: { alwaysBundle: ['@mkots/specknit-reporter-core'] },
});

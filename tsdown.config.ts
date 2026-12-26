import { defineConfig } from 'tsdown';

// Each package is one file. The reporters have what they use of the SDK in it.
export default defineConfig({
  cwd: process.cwd(),
  entry: 'src/index.ts',
  platform: 'node',
  target: 'node20',
  // `eager` also reads the types of the SDK
  dts: { eager: true },
  deps: { alwaysBundle: ['@mkots/specknit-reporter-sdk'] },
});

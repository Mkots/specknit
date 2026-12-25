import { defineConfig } from 'astro/config';

// The page is published at https://mkots.github.io/specknit/.
export default defineConfig({
  site: 'https://mkots.github.io',
  base: '/specknit/',
  devToolbar: { enabled: false },
});

import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';
import { preview } from './src/content/preview';
import { sidebar } from './src/docs/sidebar';

// The page is published at https://mkots.github.io/specknit/, and the documentation below docs/.
const site = 'https://mkots.github.io';
const base = '/specknit/';

export default defineConfig({
  site,
  base,
  devToolbar: { enabled: false },
  integrations: [
    starlight({
      title: 'specknit',
      favicon: '/favicon.png',
      logo: { src: './public/favicon.png', alt: '' },
      // The landing page has a page for unknown addresses neither.
      disable404Route: true,
      sidebar,
      head: preview(`${site}${base}`).map((attrs) => ({ tag: 'meta', attrs })),
      expressiveCode: { shiki: { langAlias: { gitignore: 'sh' } } },
      customCss: ['./src/styles/fonts.css', './src/styles/docs.css'],
      components: {
        PageTitle: './src/components/docs/PageTitle.astro',
        ThemeProvider: './src/components/docs/Nothing.astro',
        ThemeSelect: './src/components/docs/Nothing.astro',
      },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/Mkots/specknit' }],
    }),
  ],
});

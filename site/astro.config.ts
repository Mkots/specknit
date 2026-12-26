import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';
import { sidebar } from './src/docs/sidebar';

// The page is published at https://mkots.github.io/specknit/, and the documentation below docs/.
export default defineConfig({
  site: 'https://mkots.github.io',
  base: '/specknit/',
  devToolbar: { enabled: false },
  integrations: [
    starlight({
      title: 'specknit',
      favicon: '/favicon.png',
      logo: { src: './public/favicon.png', alt: '' },
      // The landing page has a page for unknown addresses neither.
      disable404Route: true,
      sidebar,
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

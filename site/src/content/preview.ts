import { hero } from './hero';

/** The same image as in the settings of the repository on GitHub. */
const image = { file: 'social-preview.png', width: 1280, height: 640 };

/** The picture that chats and social networks show for a link. `home` is the address of the site, as they need a complete one. */
// [impl:site/fr-023#1]
export const preview = (home: string) => [
  { property: 'og:image', content: `${home}${image.file}` },
  { property: 'og:image:type', content: 'image/png' },
  { property: 'og:image:width', content: `${image.width}` },
  { property: 'og:image:height', content: `${image.height}` },
  { property: 'og:image:alt', content: `specknit: ${hero.title.join(' ')} ${hero.category}.` },
  { name: 'twitter:card', content: 'summary_large_image' },
];

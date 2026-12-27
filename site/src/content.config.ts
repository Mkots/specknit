import { readdirSync, readFileSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { docsSchema } from '@astrojs/starlight/schema';
import type { Loader } from 'astro/loaders';
import { defineCollection } from 'astro:content';
import { address, page } from './docs/source';
import { release } from './docs/status';
import { titles } from './docs/titles';

/** The pages in docs/, which are written for GitHub as well. */
// [impl:documentation/fr-001#1]
const loader: Loader = {
  name: 'specknit-docs',
  async load({ store, parseData, renderMarkdown, watcher, config }) {
    const root = new URL('../', config.root);
    const directory = new URL('docs/', root);
    const isDirectory = (path: string) => statSync(new URL(path, root)).isDirectory();
    const read = async () => {
      store.clear();
      for (const file of readdirSync(directory, { recursive: true, encoding: 'utf8' }).filter((name) => name.endsWith('.md'))) {
        const url = new URL(file, directory);
        const { title, description, body } = page(readFileSync(url, 'utf8'), file, { base: config.base, release, isDirectory });
        const id = address(file);
        const shown = titles[file];
        const head = shown
          ? [
              { tag: 'title', content: `${shown} | specknit` },
              { tag: 'meta', attrs: { property: 'og:title', content: shown } },
            ]
          : [];
        const data = await parseData({ id, data: { title, description, head, editUrl: `https://github.com/Mkots/specknit/blob/main/docs/${file}` } });
        store.set({ id, data, body, filePath: `../docs/${file}`, rendered: await renderMarkdown(body, { fileURL: url }) });
      }
    };
    await read();
    watcher?.add(fileURLToPath(directory));
    watcher?.on('change', (path) => {
      if (path.startsWith(fileURLToPath(directory))) void read();
    });
  },
};

export const collections = { docs: defineCollection({ loader, schema: docsSchema() }) };

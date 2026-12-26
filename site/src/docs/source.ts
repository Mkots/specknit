import { posix } from 'node:path';

const repository = 'https://github.com/Mkots/specknit';
const url = /^[a-z][a-z+.-]*:/i;

/** The address of a page below the base of the site, without slashes around it. docs/README.md is the first page. */
export const address = (file: string) => posix.join('docs', file.replace(/(^|\/)README\.md$/, '').replace(/\.md$/, '')).replace(/\/$/, '');

/** A link in docs/ that GitHub follows, as the site needs it: to a page, or to a file on GitHub. */
// [impl:documentation/fr-002#1]
export function link(from: string, target: string, base: string, isDirectory: (path: string) => boolean): string {
  if (url.test(target) || target.startsWith('#')) return target;
  const [path = '', section] = target.split('#');
  const anchor = section ? `#${section}` : '';
  const file = posix.join('docs', posix.dirname(from), path).replace(/\/$/, '');
  if (file.startsWith('docs/') && file.endsWith('.md')) return `${base}${address(file.slice('docs/'.length))}/${anchor}`;
  return `${repository}/${isDirectory(file) ? 'tree' : 'blob'}/main/${file}${anchor}`;
}

/** Applies `change` to what is no block of code. */
function outsideOfCode(text: string, change: (text: string) => string): string {
  return text
    .split(/(^( *)```[\s\S]*?^\2```$)/m)
    .map((part, index) => (index % 3 === 0 ? change(part) : index % 3 === 1 ? part : ''))
    .join('');
}

const newer = (version: string, than: string) => version.localeCompare(than, 'en', { numeric: true }) > 0;

/** Says which parts are not in the current release: a line `*Since 1.2.3.*` in docs/ stands for what follows it. */
// [impl:documentation/fr-006#1]
export const markUnreleased = (text: string, release: string) =>
  text.replace(/^\*Since (\d+\.\d+\.\d+)\.\*$/gm, (line, version: string) =>
    newer(version, release) ? `*Not released yet: on \`main\`, and in ${version}.*` : line,
  );

const plain = (text: string) =>
  text
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*`]/g, '')
    .replace(/\s+/g, ' ')
    .trim();

export type Page = { title: string; description: string; body: string };

/** The title of a page is its heading, and the first paragraph describes it for search engines. */
// [impl:documentation/fr-007#1]
export function page(source: string, file: string, options: { base: string; release: string; isDirectory: (path: string) => boolean }): Page {
  const [, title, rest] = /^# (.+)\n([\s\S]*)$/.exec(source) ?? [];
  if (!title || !rest) throw new Error(`docs/${file} does not start with a heading`);
  const first = rest.split(/\n{2,}/).find((part) => /^[\p{L}`*[]/u.test(part.trim()) && !part.includes('```'));
  if (!first) throw new Error(`docs/${file} has no paragraph`);
  const [sentence = ''] = plain(first).split(/(?<=[.:]) (?=\p{Lu})/u);
  const body = outsideOfCode(rest, (text) =>
    markUnreleased(text, options.release).replace(
      /\]\(([^)\s]+)\)/g,
      (_, target: string) => `](${link(file, target, options.base, options.isDirectory)})`,
    ),
  );
  return { title: plain(title), description: sentence.replace(/:$/, '.'), body };
}

const repository = 'https://github.com/Mkots/specknit';

/** A file or directory of the repository. The tests check that it exists. */
const file = (path: string) => `${repository}/blob/main/${path}`;
const directory = (path: string) => `${repository}/tree/main/${path}`;

/** A page of the documentation. The tests check that it exists. */
export const docs = (page: string) => `${import.meta.env.BASE_URL}docs/${page.replace(/(?<=[^/])$/, '/')}`;

// [impl:site/fr-008#2]
export const links = {
  repository,
  docs: docs(''),
  npm: 'https://www.npmjs.com/package/specknit',
  releases: `${repository}/releases`,
  start: docs('getting-started/workflow'),
  byHand: docs('guides/without-the-skills'),
  versions: file('CONTRIBUTING.md#versions'),
  license: file('LICENSE'),
  security: file('SECURITY.md'),
  example: directory('examples/turborepo'),
  exampleSpec: file('examples/turborepo/specs/001-greeting/spec.md'),
  specification: file('specs/038-site/spec.md'),
  specKit: 'https://github.com/github/spec-kit',
  flashtrace: 'https://flashtrace.github.io/',
  googleData: 'https://policies.google.com/technologies/partner-sites',
  demo: `${import.meta.env.BASE_URL}demo.mp4`,
  demoPicture: `${import.meta.env.BASE_URL}demo.jpg`,
  icon: `${import.meta.env.BASE_URL}favicon.png`,
  touchIcon: `${import.meta.env.BASE_URL}apple-touch-icon.png`,
};

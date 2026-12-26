const repository = 'https://github.com/Mkots/specknit';

/** A file or directory of the repository. The tests check that it exists. */
const file = (path: string) => `${repository}/blob/main/${path}`;
const directory = (path: string) => `${repository}/tree/main/${path}`;

/** A section of the README. The tests check that it exists. */
export const readme = (section: string) => `${repository}#${section}`;

// [impl:site/fr-008#1]
export const links = {
  repository,
  wiki: `${repository}/wiki`,
  npm: 'https://www.npmjs.com/package/specknit',
  releases: `${repository}/releases`,
  start: `${repository}/wiki/Getting-Started`,
  versions: file('CONTRIBUTING.md#versions'),
  license: file('LICENSE'),
  security: file('SECURITY.md'),
  example: directory('examples/turborepo'),
  exampleSpec: file('examples/turborepo/specs/001-greeting/spec.md'),
  specification: file('specs/038-site/spec.md'),
  specKit: 'https://github.com/github/spec-kit',
  flashtrace: 'https://flashtrace.github.io/',
  googleData: 'https://policies.google.com/technologies/partner-sites',
  icon: `${import.meta.env.BASE_URL}favicon.png`,
  touchIcon: `${import.meta.env.BASE_URL}apple-touch-icon.png`,
};

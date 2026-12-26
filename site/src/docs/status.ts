import manifest from '../../../Cargo.toml?raw';

/** The version of the program in this repository, which is the last release between two of them. */
export const release = /^version = "(.+)"$/m.exec(manifest)?.[1] ?? '';

/** Which specknit a page is about. */
// [impl:documentation/fr-006-page#1]
export const status = {
  text: `For specknit ${release}. What is not released yet says so.`,
  link: { text: 'Releases', href: 'https://github.com/Mkots/specknit/releases' },
};

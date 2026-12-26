import { links } from './links';

/** The property in Google Analytics. It is in every page that uses it, and no secret. */
export const measurementId = 'G-H73ZC6SG47';

/** Shows Google Search Console who owns the site. It is public, and sends nothing. */
// [impl:site/fr-017#1]
export const siteVerification = 'rFyhQGIGogR5QGnkv9UXyr6Ma3TNOXLlW9d16ybyey8';

export const consent = {
  question: 'May we count your visit?',
  text: 'Google Analytics would set cookies and tell us how many people come here and what they click. Nothing of it is loaded unless you allow it.',
  decline: 'Decline',
  allow: 'Allow',
};

// [impl:site/fr-016#1]
export const privacy = {
  text: 'This page uses Google Analytics only if you allow it. Then Google receives which parts of the page you use, where you came from, and data about your browser, and keeps cookies for up to six months. Ads and their personalization are turned off. If you decline, only that choice is stored, in your browser.',
  more: { text: 'How Google uses the data', href: links.googleData },
  change: 'Change your choice',
};

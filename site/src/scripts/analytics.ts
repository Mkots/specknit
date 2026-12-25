import { measurementId } from '../content/privacy';

declare global {
  interface Window {
    dataLayer?: unknown[];
    [disabled: `ga-disable-${string}`]: boolean | undefined;
  }
}

const path = import.meta.env.BASE_URL;
const sixMonths = 60 * 60 * 24 * 180;

/** Google's tag reads `arguments` objects and ignores arrays. */
function gtag(..._: unknown[]): void {
  window.dataLayer?.push(arguments);
}

/** Load Google Analytics and count the visit. Only called after the visitor agreed. */
// [impl:site/fr-015#1]
export function count(): void {
  window[`ga-disable-${measurementId}`] = false;
  if (window.dataLayer) return;
  window.dataLayer = [];
  gtag('consent', 'default', {
    analytics_storage: 'granted',
    ad_storage: 'denied',
    ad_user_data: 'denied',
    ad_personalization: 'denied',
  });
  gtag('js', new Date());
  gtag('config', measurementId, {
    allow_google_signals: false,
    allow_ad_personalization_signals: false,
    cookie_expires: sixMonths,
    // Other projects have their pages on the same host.
    cookie_path: path,
  });
  const script = document.createElement('script');
  script.async = true;
  script.src = `https://www.googletagmanager.com/gtag/js?id=${measurementId}`;
  document.head.append(script);
}

/** Stop counting, and remove the cookies of an earlier consent. */
export function forget(): void {
  window[`ga-disable-${measurementId}`] = true;
  for (const cookie of document.cookie.split('; ')) {
    const [name = ''] = cookie.split('=');
    if (name !== '_ga' && !name.startsWith('_ga_')) continue;
    for (const domain of ['', `; domain=${location.hostname}`]) {
      document.cookie = `${name}=; max-age=0; path=${path}${domain}`;
    }
  }
}

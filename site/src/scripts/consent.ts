import { count, forget } from './analytics';

type Choice = 'allowed' | 'declined';

const key = 'specknit-analytics';

/** Without access to the storage, a choice lasts as long as the page is open. */
function remembered(): Choice | undefined {
  try {
    const value = localStorage.getItem(key);
    return value === 'allowed' || value === 'declined' ? value : undefined;
  } catch {
    return undefined;
  }
}

function remember(choice: Choice): void {
  try {
    localStorage.setItem(key, choice);
  } catch {
    // The banner asks again on the next visit.
  }
}

const banner = document.querySelector<HTMLElement>('[data-consent]');
const change = document.querySelector<HTMLButtonElement>('[data-consent-change]');

// Both parts are hidden in the page, because without this script nothing is counted.
// [impl:site/fr-014#1]
if (banner && change) {
  let back: HTMLElement | null = document.querySelector('main');

  banner.addEventListener('click', (event) => {
    const choice = (event.target as HTMLElement).closest<HTMLElement>('[data-choice]')?.dataset.choice as Choice | undefined;
    if (!choice) return;
    remember(choice);
    if (choice === 'allowed') count();
    else forget();
    banner.hidden = true;
    // The button that had the focus is gone.
    back?.focus({ preventScroll: true });
  });

  change.addEventListener('click', () => {
    back = change;
    banner.hidden = false;
    banner.querySelector('button')?.focus();
  });
  change.hidden = false;

  const start = remembered();
  if (start === 'allowed') count();
  banner.hidden = start !== undefined;

  // The answer in one tab holds for the others, too. The key is null if the storage was cleared.
  window.addEventListener('storage', (event) => {
    if (event.key !== key && event.key !== null) return;
    const choice = remembered();
    if (choice === 'allowed') count();
    else forget();
    banner.hidden = choice !== undefined;
  });
}

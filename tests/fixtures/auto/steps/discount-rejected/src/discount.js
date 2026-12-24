// [impl:checkout/fr-002#1]
export function discount(cents, percent) {
  return Math.floor((cents * (100 - percent)) / 100);
}

// [impl:checkout/fr-002#1]
export function discount(cents, percent) {
  if (!(percent >= 0 && percent <= 100)) {
    throw new RangeError(`not a percentage: ${percent}`);
  }
  return Math.floor((cents * (100 - percent)) / 100);
}

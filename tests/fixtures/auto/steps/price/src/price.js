// [impl:checkout/fr-001#1]
export function parsePrice(text) {
  if (!/^\d+\.\d{2}$/.test(text)) {
    throw new RangeError(`not a price: ${text}`);
  }
  return Number(text.replace(".", ""));
}

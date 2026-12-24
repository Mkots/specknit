// [impl:checkout/fr-003#1]
export function shipping(cents) {
  return cents < 5000 ? 490 : 0;
}

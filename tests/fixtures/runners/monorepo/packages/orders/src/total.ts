// [impl:shop/fr-002#1]
export function total(prices: number[]): number {
  return prices.reduce((sum, price) => sum + price, 0)
}

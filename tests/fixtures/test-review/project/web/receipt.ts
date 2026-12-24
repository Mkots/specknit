// [impl:shop/fr-008#1]
export function receipt(order: { number: number; total: string }): string {
  return `<h1>Order ${order.number}</h1><p>${order.total}</p>`;
}

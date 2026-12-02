// Orders by id. In-memory stand-in for the order service.
const orders = new Map([
  ['o1', {
    id: 'o1',
    store: 'trailhead',
    customer: { id: 'cu-5', email: 'ana@example.com', name: 'Ana Souza' },
    shippingAddress: { line1: '12 Rua das Flores', city: 'Porto Alegre', country: 'BR' },
    lines: [
      { sku: 'TR3-42', name: 'Trail Runner 3', quantity: 1, unitPriceCents: 12900 },
      { sku: 'SP28', name: 'Summit Pack 28L', quantity: 2, unitPriceCents: 8900 },
    ],
  }],
]);

export async function getOrder(id) {
  return orders.get(id) ?? null;
}

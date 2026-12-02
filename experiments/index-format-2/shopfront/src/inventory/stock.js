// Stock on hand per SKU, as last reported by the warehouse. In-memory
// stand-in for the inventory table.
const levels = new Map([
  ['TR3-42', 14],
  ['SP28', 3],
  ['OAK-1', 6],
  ['LIN-1', 12],
]);

export function getStock(sku) {
  return levels.get(sku) ?? null;
}

export function setStock(sku, quantity) {
  levels.set(sku, quantity);
}

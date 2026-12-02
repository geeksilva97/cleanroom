// Packing slip PDF the warehouse prints and puts in the box.
import { getOrder } from '../orders/store.js';

/** Order ids a slip was requested for, in order. */
export const requested = [];

export async function renderPackingSlip(orderId) {
  requested.push(orderId);
  const order = await getOrder(orderId);
  if (!order) throw new Error(`unknown order: ${orderId}`);
  // Stand-in for the PDF renderer, which takes a few seconds per slip.
  await new Promise((resolve) => setTimeout(resolve, 50));
  const lines = order.lines.map((l) => `${l.quantity} x ${l.sku}`).join('\n');
  return Buffer.from(`%PDF-1.4\n% packing slip ${order.id}\n${lines}\n`);
}

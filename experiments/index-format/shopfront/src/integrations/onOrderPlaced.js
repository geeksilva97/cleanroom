import { dispatch } from './engine.js';
import { notifyStocklane } from './stocklane.js';
import { notifyLedgerly } from './ledgerly.js';

export async function onOrderPlaced(order) {
  await notifyStocklane(order);
  await notifyLedgerly(order);
  for (const line of order.lines) {
    await dispatch('order.placed', { orderId: order.id, sku: line.sku, quantity: line.quantity });
  }
}

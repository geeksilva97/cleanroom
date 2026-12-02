import { dispatch } from './engine.js';
import { notifyStocklane } from './stocklane.js';
import { notifyLedgerly } from './ledgerly.js';

/**
 * @typedef {{ id: string, store: string,
 *   customer: { id: string, email: string, name: string },
 *   shippingAddress: { line1: string, city: string, country: string },
 *   lines: { sku: string, name: string, quantity: number, unitPriceCents: number }[] }} Order
 */

/** @param {Order} order */
export async function onOrderPlaced(order) {
  await notifyStocklane(order);
  await notifyLedgerly(order);
  for (const line of order.lines) {
    await dispatch('order.placed', { orderId: order.id, sku: line.sku, quantity: line.quantity });
  }
}

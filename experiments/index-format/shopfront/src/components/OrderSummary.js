import { formatMoney } from '../lib/money.js';

export function OrderSummary({ cart, store }) {
  const total = cart.items.reduce((sum, i) => sum + i.unitPriceCents * i.quantity, 0);
  return `<section class="order-summary">
  <p>Total: <strong>${formatMoney(total, store.currency, store.locale)}</strong></p>
</section>`;
}

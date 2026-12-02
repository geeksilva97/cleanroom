import { formatMoney } from '../lib/money.js';
import { t } from '../i18n/t.js';

export function OrderSummary({ cart, store }) {
  const total = cart.items.reduce((sum, i) => sum + i.unitPriceCents * i.quantity, 0);
  return `<section class="order-summary">
  <p>${t(store, 'summary.total')}: <strong>${formatMoney(total, store.currency, store.locale)}</strong></p>
</section>`;
}

import { fetchCart } from '../api/client.js';
import { OrderSummary } from '../components/OrderSummary.js';
import { track } from '../analytics/track.js';
import { t } from '../i18n/t.js';

export async function renderCartPage({ store, cartId }) {
  const cart = await fetchCart(store, cartId);
  if (!cart || cart.items.length === 0) return `<p>${t(store, 'cart.empty')}</p>`;
  track('cart_viewed', { store: store.slug, cartId });
  const rows = cart.items
    .map((i) => `<li class="line-item"><span>${i.name}</span> × <span>${i.quantity}</span></li>`)
    .join('\n');
  return `<main class="cart">
  <ul>
${rows}
  </ul>
${OrderSummary({ cart, store })}
</main>`;
}

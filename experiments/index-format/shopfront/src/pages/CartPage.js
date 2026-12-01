import { fetchCart } from '../api/client.js';
import { OrderSummary } from '../components/OrderSummary.js';

export async function renderCartPage({ store, cartId }) {
  const cart = await fetchCart(store, cartId);
  if (!cart || cart.items.length === 0) return '<p>Your cart is empty.</p>';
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

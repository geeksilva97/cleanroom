import { fetchCart } from '../api/client.js';
import { CheckoutButton } from '../components/CheckoutButton.js';
import { OrderSummary } from '../components/OrderSummary.js';

export async function renderCheckoutPage({ store, cartId }) {
  const cart = await fetchCart(store, cartId);
  return `<main class="checkout">
${OrderSummary({ cart, store })}
${CheckoutButton({ store, disabled: !cart || cart.items.length === 0 })}
</main>`;
}

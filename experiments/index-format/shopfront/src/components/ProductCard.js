import { formatMoney } from '../lib/money.js';

export function ProductCard({ product, store }) {
  return `<article class="product-card">
  <h3>${product.name}</h3>
  <p class="price">${formatMoney(product.priceCents, store.currency, store.locale)}</p>
</article>`;
}

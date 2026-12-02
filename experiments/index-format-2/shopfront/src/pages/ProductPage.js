import { fetchProduct } from '../api/client.js';
import { track } from '../analytics/track.js';
import { t } from '../i18n/t.js';

export async function renderProductPage({ store, slug }) {
  const product = await fetchProduct(store, slug);
  if (!product) return `<h1>${t(store, 'product.notFound')}</h1>`;
  track('product_viewed', { store: store.slug, productId: product.id });
  return `<main class="product">
  <h1>${product.name}</h1>
  <p class="price">$${(product.priceCents / 100).toFixed(2)}</p>
  <p>${product.description ?? ''}</p>
  <button class="btn btn-primary">${t(store, 'product.addToCart')}</button>
</main>`;
}

import { fetchProduct } from '../api/client.js';

export async function renderProductPage({ store, slug }) {
  const product = await fetchProduct(store, slug);
  if (!product) return '<h1>Not found</h1>';
  return `<main class="product">
  <h1>${product.name}</h1>
  <p class="price">$${(product.priceCents / 100).toFixed(2)}</p>
  <p>${product.description ?? ''}</p>
  <button class="btn btn-primary">Add to cart</button>
</main>`;
}

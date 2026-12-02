import test from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from '../src/tenants/index.js';
import { renderProductPage } from '../src/pages/ProductPage.js';
import { renderCartPage } from '../src/pages/CartPage.js';
import { renderCheckoutPage } from '../src/pages/CheckoutPage.js';

test('product page shows the product name', async () => {
  const html = await renderProductPage({ store: getStore('trailhead'), slug: 'trail-runner' });
  assert.match(html, /Trail Runner 3/);
});

test('cart page lists line items', async () => {
  const html = await renderCartPage({ store: getStore('trailhead'), cartId: 'c1' });
  assert.match(html, /Summit Pack 28L/);
});

test('checkout page has a checkout button', async () => {
  const html = await renderCheckoutPage({ store: getStore('lumen'), cartId: 'c9' });
  assert.match(html, /btn-checkout/);
});

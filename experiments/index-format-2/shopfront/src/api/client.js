import { query } from './backend.js';

export const PRODUCT_FIELDS = ['id', 'slug', 'name', 'description', 'priceCents', 'images'];
export const CART_FIELDS = ['id'];
export const CART_ITEM_FIELDS = ['productId', 'name', 'quantity', 'unitPriceCents'];

export function fetchProduct(store, slug) {
  return query('product', { store: store.slug, slug }, PRODUCT_FIELDS);
}

export function fetchCart(store, id) {
  return query('cart', { store: store.slug, id }, CART_FIELDS, CART_ITEM_FIELDS);
}

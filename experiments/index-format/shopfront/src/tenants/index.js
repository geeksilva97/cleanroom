import { readFileSync } from 'node:fs';

const stores = JSON.parse(
  readFileSync(new URL('./stores.json', import.meta.url), 'utf8'),
);

export function getStore(slug) {
  const store = stores.find((s) => s.slug === slug);
  if (!store) throw new Error(`unknown store: ${slug}`);
  return store;
}

export function listStores() {
  return stores.map((s) => s.slug);
}

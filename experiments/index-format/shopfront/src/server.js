import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { getStore } from './tenants/index.js';
import { resolveTheme, toCssVars } from './theme/resolve.js';
import { renderProductPage } from './pages/ProductPage.js';
import { renderCartPage } from './pages/CartPage.js';
import { renderCheckoutPage } from './pages/CheckoutPage.js';

const css = readFileSync(new URL('./styles/components.css', import.meta.url), 'utf8');

function layout(store, body) {
  return `<!doctype html><html><head><title>${store.name}</title>
<style>${toCssVars(resolveTheme(store))}\n${css}</style></head><body>${body}</body></html>`;
}

createServer(async (req, res) => {
  const url = new URL(req.url, 'http://localhost');
  const store = getStore(url.searchParams.get('store') ?? 'trailhead');
  let body;
  if (url.pathname.startsWith('/p/')) body = await renderProductPage({ store, slug: url.pathname.slice(3) });
  else if (url.pathname === '/cart') body = await renderCartPage({ store, cartId: url.searchParams.get('id') });
  else if (url.pathname === '/checkout') body = await renderCheckoutPage({ store, cartId: url.searchParams.get('id') });
  else body = `<h1>${store.name}</h1>`;
  res.setHeader('content-type', 'text/html; charset=utf-8');
  res.end(layout(store, body));
}).listen(process.env.PORT ?? 3000);

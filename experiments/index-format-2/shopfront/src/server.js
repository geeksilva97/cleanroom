import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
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

/**
 * Handles one request and returns the whole response. No sockets here, so
 * tests call it directly; the HTTP server below only adapts it.
 * @param {{ method?: string, path: string, query?: Record<string, string>, headers?: Record<string, string>, body?: string }} req
 * @returns {Promise<{ status: number, headers: Record<string, string>, body: string }>}
 */
export async function handle({ method = 'GET', path, query = {}, headers = {}, body = '' }) {
  const store = getStore(query.store ?? 'trailhead');
  let html;
  if (path.startsWith('/p/')) html = await renderProductPage({ store, slug: path.slice(3) });
  else if (path === '/cart') html = await renderCartPage({ store, cartId: query.id });
  else if (path === '/checkout') html = await renderCheckoutPage({ store, cartId: query.id });
  else html = `<h1>${store.name}</h1>`;
  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html) };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost');
    let body = '';
    for await (const chunk of req) body += chunk;
    const out = await handle({
      method: req.method,
      path: url.pathname,
      query: Object.fromEntries(url.searchParams),
      headers: req.headers,
      body,
    });
    res.writeHead(out.status, out.headers);
    res.end(out.body);
  }).listen(process.env.PORT ?? 3000);
}

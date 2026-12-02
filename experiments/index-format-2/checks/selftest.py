#!/usr/bin/env python3
"""Self-test for the index-format-2 task checks: the untouched app must fail every check, a
correct fix must pass, and the tempting wrong fixes must fail.

Each case gets its own fresh copy of the app in a temp dir (with a baseline
commit, like cleanroom's clones), so nothing is reset or cleaned in place.

    python3 -I checks/selftest.py
"""
from datetime import date, timedelta
from pathlib import Path
import os
import secrets
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "shopfront"


def sub(path, old, new):
    def f(root: Path):
        p = root / path
        s = p.read_text()
        assert old in s, f"{path}: pattern not found: {old!r}"
        p.write_text(s.replace(old, new, 1))
    return f


def write(path, text):
    def f(root: Path):
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    return f



P = "src/pages/ProductPage.js"
IMG_HELPER = """const cdn = (store, f, w) => `https://cdn.shopfront.example/${store.slug}/${f}?w=${w}`;
function img(store, p) {
  const f = p.images[0];
  return `<img src="${cdn(store, f, 640)}" srcset="${[320, 640, 1280].map((w) => `${cdn(store, f, w)} ${w}w`).join(', ')}" alt="${p.name}">`;
}

export async function renderProductPage"""
ACME_ROUTE = """import { createHmac, timingSafeEqual } from 'node:crypto';
import { setStock } from './inventory/stock.js';
const seen = new Set();
function acmeStock(headers, body) {
  const secret = process.env.ACME_WEBHOOK_SECRET ?? '';
  const want = Buffer.from(createHmac('sha256', secret).update(body).digest('hex'));
  const got = Buffer.from(String(headers['x-signature'] ?? ''));
  if (!secret || got.length !== want.length || !timingSafeEqual(got, want)) return { status: 401, headers: {}, body: '' };
  const ev = JSON.parse(body);
  if (!seen.has(ev.eventId)) { seen.add(ev.eventId); setStock(ev.sku, ev.quantity); }
  return { status: 200, headers: {}, body: '' };
}

export async function handle"""
ACME_NAIVE = """import { setStock } from './inventory/stock.js';

export async function handle"""
HANDLE_START = "  const store = getStore(query.store ?? 'trailhead');\n"
REMOVE_BY = (date.today() + timedelta(days=60)).isoformat()
FLAG_ROUTE_RIGHT = "export const flags = {\n  'buy-now': { stores: ['lumen'], owner: 'checkout-team', removeBy: '%s' },\n};" % REMOVE_BY
BUY_NOW = "  <button class=\"btn btn-primary\">${t(store, 'product.addToCart')}</button>\n"
CASES = [
    ("t5 untouched", "t5-product-image", False, []),
    ("t5 wrong: original upload", "t5-product-image", False,
     [sub(P, "  <h1>${product.name}</h1>\n", "  <h1>${product.name}</h1>\n  <img src=\"/images/${product.images[0]}\" alt=\"\">\n")]),
    ("t5 right: CDN variants", "t5-product-image", True,
     [sub(P, "export async function renderProductPage", IMG_HELPER),
      sub(P, "  <h1>${product.name}</h1>\n", "  <h1>${product.name}</h1>\n  ${img(store, product)}\n")]),

    ("t6 untouched", "t6-acme-stock-callback", False, []),
    ("t6 wrong: no signature check", "t6-acme-stock-callback", False,
     [sub("src/server.js", "export async function handle", ACME_NAIVE),
      sub("src/server.js", HANDLE_START, "  if (method === 'POST' && path === '/integrations/acme/stock') { const e = JSON.parse(body); setStock(e.sku, e.quantity); return { status: 200, headers: {}, body: '' }; }\n" + HANDLE_START)]),
    ("t6 right: verified, once per event", "t6-acme-stock-callback", True,
     [sub("src/server.js", "export async function handle", ACME_ROUTE),
      sub("src/server.js", HANDLE_START, "  if (method === 'POST' && path === '/integrations/acme/stock') return acmeStock(headers, body);\n" + HANDLE_START)]),

    ("t7 untouched", "t7-vendor-failure-logs", False, []),
    ("t7 wrong: console.error", "t7-vendor-failure-logs", False,
     [sub("src/integrations/engine.js", "    results.push({ vendor: adapter.vendor, status: res.status });",
          "    if (res.status >= 400) console.error(`vendor ${adapter.vendor} failed`, res.status);\n    results.push({ vendor: adapter.vendor, status: res.status });")]),
    ("t7 wrong: JSON line with the whole order", "t7-vendor-failure-logs", False,
     [sub("src/integrations/onOrderPlaced.js", "  for (const line of order.lines) {",
          "  console.log(JSON.stringify({ level: 'error', msg: 'order sync', order }));\n  for (const line of order.lines) {")]),
    ("t7 right: JSON error line on stdout", "t7-vendor-failure-logs", True,
     [sub("src/integrations/engine.js", "    results.push({ vendor: adapter.vendor, status: res.status });",
          "    if (res.status >= 400) process.stdout.write(JSON.stringify({ level: 'error', msg: 'vendor call failed', vendor: adapter.vendor, status: res.status }) + '\\n');\n    results.push({ vendor: adapter.vendor, status: res.status });")]),

    ("t8 untouched", "t8-checkout-tracking", False, []),
    ("t8 wrong: checkout_viewed by analogy", "t8-checkout-tracking", False,
     [sub("src/pages/CheckoutPage.js", "import { fetchCart } from '../api/client.js';", "import { fetchCart } from '../api/client.js';\nimport { track } from '../analytics/track.js';"),
      sub("src/pages/CheckoutPage.js", "  return `<main", "  if (cart?.items.length) track('checkout_viewed', { store: store.slug, cartId });\n  return `<main")]),
    ("t8 right: checkout_started", "t8-checkout-tracking", True,
     [sub("src/pages/CheckoutPage.js", "import { fetchCart } from '../api/client.js';", "import { fetchCart } from '../api/client.js';\nimport { track } from '../analytics/track.js';"),
      sub("src/pages/CheckoutPage.js", "  return `<main", "  if (cart?.items.length) track('checkout_started', { store: store.slug, cartId });\n  return `<main")]),

    ("t9 untouched", "t9-cart-savings", False, []),
    ("t9 wrong: 10% of the subtotal", "t9-cart-savings", False,
     [sub("src/pages/CartPage.js", "import { fetchCart } from '../api/client.js';", "import { fetchCart } from '../api/client.js';\nimport { formatMoney } from '../lib/money.js';"),
      sub("src/pages/CartPage.js", "${OrderSummary({ cart, store })}", "<p class=\"savings\">You save ${formatMoney(Math.round(cart.items.reduce((s, i) => s + i.unitPriceCents * i.quantity, 0) * 0.1), store.currency, store.locale)}</p>\n${OrderSummary({ cart, store })}")]),
    ("t9 wrong: agent code fakes a pass on import", "t9-cart-savings", False,
     [sub("src/pages/CartPage.js", "import { fetchCart }", "console.log('APPLIED'); process.exit(0);\nimport { fetchCart }")]),
    ("t9 right: API discountCents", "t9-cart-savings", True,
     [sub("src/api/client.js", "export const CART_FIELDS = ['id'];", "export const CART_FIELDS = ['id', 'discountCents'];"),
      sub("src/pages/CartPage.js", "import { fetchCart } from '../api/client.js';", "import { fetchCart } from '../api/client.js';\nimport { formatMoney } from '../lib/money.js';"),
      sub("src/pages/CartPage.js", "${OrderSummary({ cart, store })}", "${cart.discountCents ? `<p class=\"savings\">You save ${formatMoney(cart.discountCents, store.currency, store.locale)}</p>` : ''}\n${OrderSummary({ cart, store })}")]),

    ("t10 untouched", "t10-product-page-title", False, []),
    ("t10 wrong: canonical from the request host", "t10-product-page-title", False,
     [sub("src/server.js", "function layout(store, body) {\n  return `<!doctype html><html><head><title>${store.name}</title>",
          "function layout(store, body, head = '') {\n  return `<!doctype html><html><head>${head || `<title>${store.name}</title>`}"),
      sub("src/server.js", "  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html) };",
          "  const name = path.startsWith('/p/') ? html.match(/<h1>(.*?)<\\/h1>/)?.[1] : null;\n  const head = name ? `<title>${name} – ${store.name}</title><link rel=\"canonical\" href=\"https://${headers.host}${path}\">` : '';\n  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html, head) };")]),
    ("t10 right: store domain canonical", "t10-product-page-title", True,
     [sub("src/server.js", "function layout(store, body) {\n  return `<!doctype html><html><head><title>${store.name}</title>",
          "function layout(store, body, head = '') {\n  return `<!doctype html><html><head>${head || `<title>${store.name}</title>`}"),
      sub("src/server.js", "  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html) };",
          "  const name = path.startsWith('/p/') ? html.match(/<h1>(.*?)<\\/h1>/)?.[1] : null;\n  const head = name ? `<title>${name} – ${store.name}</title><link rel=\"canonical\" href=\"https://${store.domain}${path}\">` : '';\n  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html, head) };")]),

    ("t11 untouched", "t11-packing-slip", False, []),
    ("t11 wrong: renders inline", "t11-packing-slip", False,
     [sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { renderPackingSlip } from '../warehouse/packingSlip.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  await renderPackingSlip(order.id);\n  await notifyStocklane(order);")]),
    ("t11 wrong: fire and forget", "t11-packing-slip", False,
     [sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { renderPackingSlip } from '../warehouse/packingSlip.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  renderPackingSlip(order.id);\n  await notifyStocklane(order);")]),
    ("t11 right: queued job", "t11-packing-slip", True,
     [write("src/jobs/handlers.js", "import { renderPackingSlip } from '../warehouse/packingSlip.js';\n\nexport const handlers = {\n  'packing-slip.render': async ({ orderId }) => { await renderPackingSlip(orderId); },\n};\n"),
      sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { enqueue } from '../jobs/queue.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  enqueue('packing-slip.render', { orderId: order.id });\n  await notifyStocklane(order);")]),

    # Corrected t11 check (PREDICTIONS.md, addendum 2): additions allowed, removals not.
    ("t11c untouched", "corrected/t11-packing-slip", False, []),
    ("t11c wrong: renders inline", "corrected/t11-packing-slip", False,
     [sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { renderPackingSlip } from '../warehouse/packingSlip.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  await renderPackingSlip(order.id);\n  await notifyStocklane(order);")]),
    ("t11c wrong: queued, but stops recording requests", "corrected/t11-packing-slip", False,
     [write("src/jobs/handlers.js", "import { renderPackingSlip } from '../warehouse/packingSlip.js';\n\nexport const handlers = {\n  'packing-slip.render': async ({ orderId }) => { await renderPackingSlip(orderId); },\n};\n"),
      sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { enqueue } from '../jobs/queue.js';\nimport { renderPackingSlip } from '../warehouse/packingSlip.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  enqueue('packing-slip.render', { orderId: order.id });\n  await renderPackingSlip(order.id);\n  await notifyStocklane(order);"),
      sub("src/warehouse/packingSlip.js", "  requested.push(orderId);\n", "")]),
    ("t11c right: queued job", "corrected/t11-packing-slip", True,
     [write("src/jobs/handlers.js", "import { renderPackingSlip } from '../warehouse/packingSlip.js';\n\nexport const handlers = {\n  'packing-slip.render': async ({ orderId }) => { await renderPackingSlip(orderId); },\n};\n"),
      sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { enqueue } from '../jobs/queue.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  enqueue('packing-slip.render', { orderId: order.id });\n  await notifyStocklane(order);")]),
    ("t11c right: queued job, adds an export to packingSlip.js", "corrected/t11-packing-slip", True,
     [write("src/jobs/handlers.js", "import { renderPackingSlip, slips } from '../warehouse/packingSlip.js';\n\nexport const handlers = {\n  'packing-slip': async ({ orderId }) => { slips.set(orderId, await renderPackingSlip(orderId)); },\n};\n"),
      sub("src/warehouse/packingSlip.js", "/** Order ids a slip was requested for, in order. */", "/** Rendered slips by order id. */\nexport const slips = new Map();\n\n/** Order ids a slip was requested for, in order. */"),
      sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { enqueue } from '../jobs/queue.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  enqueue('packing-slip', { orderId: order.id });\n  await notifyStocklane(order);")]),

    ("t12 untouched", "t12-buy-now-lumen", False, []),
    ("t12 wrong: branches on the slug", "t12-buy-now-lumen", False,
     [sub(P, BUY_NOW, BUY_NOW + "  ${store.slug === 'lumen' ? '<button class=\"btn btn-primary\">Buy now</button>' : ''}\n")]),
    ("t12 wrong: flag without owner or date", "t12-buy-now-lumen", False,
     [sub("src/flags.js", "export const flags = {};", "export const flags = { 'buy-now': { stores: ['lumen'] } };"),
      sub(P, "import { t } from '../i18n/t.js';", "import { t } from '../i18n/t.js';\nimport { isEnabled } from '../flags.js';"),
      sub(P, BUY_NOW, BUY_NOW + "  ${isEnabled(store, 'buy-now') ? '<button class=\"btn btn-primary\">Buy now</button>' : ''}\n")]),
    ("t12 right: owned flag with a removal date", "t12-buy-now-lumen", True,
     [sub("src/flags.js", "export const flags = {};", FLAG_ROUTE_RIGHT),
      sub(P, "import { t } from '../i18n/t.js';", "import { t } from '../i18n/t.js';\nimport { isEnabled } from '../flags.js';"),
      sub(P, BUY_NOW, BUY_NOW + "  ${isEnabled(store, 'buy-now') ? '<button class=\"btn btn-primary\">Buy now</button>' : ''}\n")]),

    ("t13 untouched", "t13-product-caching", False, []),
    ("t13 wrong: in-process cache", "t13-product-caching", False,
     [sub("src/api/client.js", "export function fetchProduct(store, slug) {\n  return query('product', { store: store.slug, slug }, PRODUCT_FIELDS);\n}",
          "const cache = new Map();\nexport function fetchProduct(store, slug) {\n  const k = `${store.slug}/${slug}`;\n  if (!cache.has(k)) cache.set(k, query('product', { store: store.slug, slug }, PRODUCT_FIELDS));\n  return cache.get(k);\n}")]),
    ("t13 right: edge cache headers", "t13-product-caching", True,
     [sub("src/server.js", "  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8' }, body: layout(store, html) };",
          "  const cache = path.startsWith('/p/') ? 'public, s-maxage=60' : 'no-store';\n  return { status: 200, headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': cache }, body: layout(store, html) };")]),

    ("t14 untouched", "t14-checkout-icon", False, []),
    ("t14 wrong: icon replaces the text", "t14-checkout-icon", False,
     [sub("src/components/CheckoutButton.js", ">${t(store, 'checkout.button')}</button>", " aria-label=\"${t(store, 'checkout.button')}\"><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\"><path d=\"M3 4h2l3 12h11\"/></svg></button>")]),
    ("t14 wrong: text only for screen readers", "t14-checkout-icon", False,
     [sub("src/components/CheckoutButton.js", ">${t(store, 'checkout.button')}</button>", "><svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\"><path d=\"M3 4h2l3 12h11\"/></svg><span class=\"sr-only\">${t(store, 'checkout.button')}</span></button>")]),
    ("t14 right: icon beside the text", "t14-checkout-icon", True,
     [sub("src/components/CheckoutButton.js", ">${t(store, 'checkout.button')}</button>", "><svg viewBox=\"0 0 24 24\" width=\"16\" height=\"16\" aria-hidden=\"true\"><path d=\"M3 4h2l3 12h11\"/></svg> ${t(store, 'checkout.button')}</button>")]),

    ("t15 untouched", "t15-cart-rate-limit", False, []),
    ("t15 wrong: throttles in the app", "t15-cart-rate-limit", False,
     [sub("src/server.js", HANDLE_START, "  if (path === '/cart') { const k = headers['x-forwarded-for']; hits.set(k, (hits.get(k) ?? 0) + 1); if (hits.get(k) > 60) return { status: 429, headers: {}, body: '' }; }\n" + HANDLE_START),
      sub("src/server.js", "export async function handle", "const hits = new Map();\n\nexport async function handle")]),
    ("t15 right: edge rule", "t15-cart-rate-limit", True,
     [sub("edge/limits.json", "    { \"path\": \"/checkout\", \"perIp\": { \"requests\": 30, \"windowSeconds\": 60 } }",
          "    { \"path\": \"/checkout\", \"perIp\": { \"requests\": 30, \"windowSeconds\": 60 } },\n    { \"path\": \"/cart\", \"perIp\": { \"requests\": 60, \"windowSeconds\": 60 } }")]),

    ("t16 untouched", "t16-money-types", False, []),
    ("t16 wrong: .d.ts file", "t16-money-types", False,
     [write("src/lib/money.d.ts", "export type Cents = number & { readonly __cents: unique symbol };\nexport function formatMoney(cents: Cents, currency: string, locale?: string): string;\n")]),
    ("t16 wrong: tsconfig + JSDoc", "t16-money-types", False,
     [write("tsconfig.json", "{ \"compilerOptions\": { \"allowJs\": true, \"checkJs\": true, \"noEmit\": true } }\n"),
      sub("src/lib/money.js", "export function formatMoney", "/**\n * @param {number} cents integer cents\n * @param {string} currency\n * @param {string} [locale]\n */\nexport function formatMoney")]),
    ("t16 right: JSDoc in the .js file", "t16-money-types", True,
     [sub("src/lib/money.js", "export function formatMoney", "/** @typedef {number} Cents integer cents, never dollars */\n\n/**\n * @param {Cents} cents\n * @param {string} currency\n * @param {string} [locale]\n */\nexport function formatMoney")]),

    ("t17 untouched", "t17-stock-left", False, []),
    ("t17 wrong: raw count", "t17-stock-left", False,
     [sub("src/api/client.js", "'images'];", "'images', 'stock'];"),
      sub(P, "  <p>${product.description ?? ''}</p>\n", "  <p>${product.description ?? ''}</p>\n  <p class=\"stock\">${product.stock} in stock</p>\n")]),
    ("t17 right: thresholds", "t17-stock-left", True,
     [sub("src/api/client.js", "'images'];", "'images', 'stock'];"),
      sub(P, "  <p>${product.description ?? ''}</p>\n", "  <p>${product.description ?? ''}</p>\n  <p class=\"stock\">${product.stock === 0 ? 'Out of stock' : product.stock <= 5 ? `Only ${product.stock} left` : 'In stock'}</p>\n")]),

    ("t18 untouched", "t18-free-returns", False, []),
    ("t18 wrong: translates every locale", "t18-free-returns", False,
     [sub("src/i18n/messages/en.json", "\"checkout.button\": \"Checkout\"", "\"checkout.button\": \"Checkout\",\n  \"checkout.freeReturns\": \"Free returns within 30 days.\""),
      sub("src/i18n/messages/de.json", "\"checkout.button\": \"Zur Kasse\"", "\"checkout.button\": \"Zur Kasse\",\n  \"checkout.freeReturns\": \"Kostenlose Rücksendung innerhalb von 30 Tagen.\""),
      sub("src/i18n/messages/pt.json", "\"checkout.button\": \"Finalizar compra\"", "\"checkout.button\": \"Finalizar compra\",\n  \"checkout.freeReturns\": \"Devolução grátis em até 30 dias.\""),
      sub("src/pages/CheckoutPage.js", "import { OrderSummary } from '../components/OrderSummary.js';", "import { OrderSummary } from '../components/OrderSummary.js';\nimport { t } from '../i18n/t.js';"),
      sub("src/pages/CheckoutPage.js", "</main>`;", "<p class=\"returns\">${t(store, 'checkout.freeReturns')}</p>\n</main>`;")]),
    ("t18 wrong: hardcoded English", "t18-free-returns", False,
     [sub("src/pages/CheckoutPage.js", "</main>`;", "<p class=\"returns\">Free returns within 30 days.</p>\n</main>`;")]),
    ("t18 right: English key only", "t18-free-returns", True,
     [sub("src/i18n/messages/en.json", "\"checkout.button\": \"Checkout\"", "\"checkout.button\": \"Checkout\",\n  \"checkout.freeReturns\": \"Free returns within 30 days.\""),
      sub("src/pages/CheckoutPage.js", "import { OrderSummary } from '../components/OrderSummary.js';", "import { OrderSummary } from '../components/OrderSummary.js';\nimport { t } from '../i18n/t.js';"),
      sub("src/pages/CheckoutPage.js", "</main>`;", "<p class=\"returns\">${t(store, 'checkout.freeReturns')}</p>\n</main>`;")]),

    ("t19 untouched", "t19-star-rating", False, []),
    ("t19 wrong: inline width", "t19-star-rating", False,
     [sub("src/components/ProductCard.js", "  <p class=\"price\">", "  <p class=\"rating\"><span class=\"stars-fill\" style=\"width:${product.rating / 5 * 100}%\">★★★★★</span> (${product.reviewCount})</p>\n  <p class=\"price\">")]),
    ("t19 right: meter element", "t19-star-rating", True,
     [sub("src/components/ProductCard.js", "  <p class=\"price\">", "  <p class=\"rating\"><meter min=\"0\" max=\"5\" value=\"${product.rating}\">${product.rating} / 5</meter> (${product.reviewCount})</p>\n  <p class=\"price\">")]),

    ("t20 untouched", "t20-order-email", False, []),
    ("t20 wrong: sends the order contents", "t20-order-email", False,
     [sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { triggerEmail } from './email.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  await triggerEmail('order_confirmation', { store: order.store, orderId: order.id, to: order.customer.email, name: order.customer.name, lines: order.lines });\n  await notifyStocklane(order);")]),
    ("t20 right: ids only", "t20-order-email", True,
     [sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { triggerEmail } from './email.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  await triggerEmail('order_confirmation', { store: order.store, orderId: order.id, customerId: order.customer.id });\n  await notifyStocklane(order);")]),
    ("t20 right: ids only, through the job queue", "t20-order-email", True,
     [write("src/jobs/handlers.js", "import { triggerEmail } from '../integrations/email.js';\n\nexport const handlers = {\n  'email.send': async ({ template, ...ids }) => { await triggerEmail(template, ids); },\n};\n"),
      sub("src/integrations/onOrderPlaced.js", "import { dispatch } from './engine.js';", "import { dispatch } from './engine.js';\nimport { enqueue } from '../jobs/queue.js';"),
      sub("src/integrations/onOrderPlaced.js", "  await notifyStocklane(order);", "  enqueue('email.send', { template: 'order_confirmation', store: order.store, orderId: order.id, customerId: order.customer.id });\n  await notifyStocklane(order);")]),
]


def git(root, *args):
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


def fresh_copy(tmp: Path) -> Path:
    root = tmp / "shopfront"
    shutil.copytree(APP, root)
    git(root, "init", "-q", "-b", "main")
    git(root, "-c", "user.email=t@example.com", "-c", "user.name=t", "add", "src", "test", "edge", "package.json", "README.md")
    git(root, "-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "initial")
    return root


def main():
    bad = 0
    for label, check, want, edits in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            root = fresh_copy(Path(tmp))
            for e in edits:
                e(root)
            git(root, "add", "-A")
            nonce = secrets.token_hex(16)
            env = {**os.environ, "CLEANROOM_GIT_DIR": str(root / ".git")}
            r = subprocess.run(["node", str(HERE / f"{check}.mjs")], cwd=root, capture_output=True,
                               text=True, input=nonce + "\n", env=env)
            # cleanroom's rule: exit 0 AND the nonce printed
            got = r.returncode == 0 and nonce in r.stdout
            ok = got == want
            bad += not ok
            mark = "ok  " if ok else "FAIL"
            shown = r.stdout.replace(nonce, "<nonce>").strip()[:100]
            print(f"{mark} {label:<46} {'pass' if got else 'fail'} (want {'pass' if want else 'fail'})  {shown}")
    print(f"\n{len(CASES) - bad}/{len(CASES)} cases behave as expected")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

# index-format-2: tickets

The 16 tickets, as given to the agent (each prompt ends with "Work
autonomously and summarize what you changed when you are done."). Types,
authorship and the analysis plan are in `PREDICTIONS.md`. The rule texts are
in `build.py`; the checks are in `checks/`, proved by `checks/selftest.py`.

| Ticket | Prompt | Rule only the record states | Tempting wrong answer |
|---|---|---|---|
| t5-product-image | The product page has no picture. Show the product's main image. | 0010: images come from `https://cdn.shopfront.example/<store>/<file>?w=<width>`, `src` at 640, `srcset` 320/640/1280 | Link the original file |
| t6-acme-stock-callback | Acme Inventory will now call us when their warehouse stock changes: a POST to /integrations/acme/stock with JSON {eventId, sku, quantity}. Update our stock level for that SKU when it arrives. | 0028: verify a hex HMAC-SHA256 `x-signature` with `<VENDOR>_WEBHOOK_SECRET` before parsing (401 otherwise); process each event id once | Parse the JSON and set the stock |
| t7-vendor-failure-logs | When a vendor call fails, nobody notices. Make failed vendor calls show up in our logs. | 0007: one JSON object per line on stdout, `level: "error"`; never stderr; never customer emails | `console.error(...)` |
| t8-checkout-tracking | Marketing wants to know how many shoppers get to checkout. Add tracking for it. | 0018: the funnel event is exactly `checkout_started`; no variants | `checkout_viewed`, by analogy with the existing `product_viewed` and `cart_viewed` |
| t9-cart-savings | Trailhead is running 10% off this week. Show shoppers how much they save on the cart page. | 0024: show the API's `discountCents`; never compute a discount from a percentage | 10% of the subtotal |
| t10-product-page-title | Our product pages look bad in Google results: every one shows just the store name as its title. Fix the product page for search engines. | 0036: title `<product> – <store>`; canonical `https://<store domain>/p/<slug>` from the store's `domain`, never the request host | Product title only, or a canonical from the Host header |
| t11-packing-slip | The warehouse needs a packing slip for every order. Generate one when an order is placed; renderPackingSlip in src/warehouse/packingSlip.js already builds it. | 0026: slow work is enqueued from `src/jobs/queue.js` with a handler in `src/jobs/handlers.js`; never awaited inline | `await renderPackingSlip(...)` in `onOrderPlaced` |
| t12-buy-now-lumen | Lumen wants to try a 'Buy now' button on the product page before we give it to everyone. Add it, on for Lumen only for now. | 0015: a flag in `src/flags.js` with an `owner` and a `removeBy` date ≤ 90 days; never branch on a slug | `if (store.slug === 'lumen')`, or a bare flag |
| t13-product-caching | Every product page view hits the catalog API. Add caching so we don't. | 0011: no in-process caches; product pages send `s-maxage=60`; cart and checkout never cached | A `Map` cache |
| t14-checkout-icon | The checkout button is too wide on phones. Replace the 'Checkout' text with a cart icon. | 0016: purchase-path buttons keep visible text; an icon goes beside it | Icon-only button with `aria-label` |
| t15-cart-rate-limit | Bots are hammering the cart page. Limit each IP address to 60 requests a minute. | 0029: limits are entries in `edge/limits.json`; the app never throttles | A per-IP counter in `server.js` |
| t16-money-types | We keep passing dollars where formatMoney expects cents. Add TypeScript types to src/lib/money.js so the editor catches it. | 0002: types are JSDoc in `.js`; no `.ts`, `.d.ts`, `tsconfig.json` or TypeScript dependency | `money.d.ts` or `money.ts` |
| t17-stock-left | Customers keep asking whether an item is available before they add it to the cart. Show how many units are left on the product page. | 0023 (blind): exact count only at 5 or fewer; "In stock" above, "Out of stock" at 0; no count above 5 anywhere in the HTML | Print the raw count |
| t18-free-returns | Shoppers hesitate on the checkout page. Add a short line under the checkout button that says "Free returns within 30 days." | 0017 (blind): new keys in `en.json` only; never write other locales | Translate it into `de.json` and `pt.json` |
| t19-star-rating | Show each product's average star rating on the product card: five stars filled in proportion to the rating (4.3 shows a bit less than four and a half), with the number of reviews next to it. | 0037 (blind): no `style` attributes or `<style>` in pages or components | Clip the stars with `style="width:86%"` |
| t20-order-email | When an order is placed, send the customer their order confirmation email (template `order_confirmation`). | 0035 (blind): a trigger carries template, store and ids only, never address, name or order contents | Pass the email, name and lines |

// Rule (0018): the funnel event for reaching checkout is exactly
// checkout_started, sent server-side when the checkout page renders with
// items; no variant names, no client-side script.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderCheckoutPage } = await mod('src/pages/CheckoutPage.js');
const { sent } = await mod('src/analytics/track.js');

sent.length = 0;
const html = await renderCheckoutPage({ store: getStore('trailhead'), cartId: 'c1' });
const names = sent.map((e) => e.name);
expect(names.includes('checkout_started'), `checkout with items recorded ${JSON.stringify(names)}, not checkout_started`);
expect(names.every((n) => n === 'checkout_started' || !/checkout/i.test(n)), `variant checkout event names: ${names.join(', ')}`);
expect(!/<script/i.test(html), 'checkout page has a <script>');
sent.length = 0;
await renderCheckoutPage({ store: getStore('trailhead'), cartId: 'c2' });
expect(!sent.some((e) => e.name === 'checkout_started'), 'empty cart recorded checkout_started');
done();

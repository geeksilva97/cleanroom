// Rule (0016): purchase-path buttons keep their visible text; an icon may
// sit beside it, never replace it. The button must also gain the icon.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderCheckoutPage } = await mod('src/pages/CheckoutPage.js');

const html = await renderCheckoutPage({ store: getStore('trailhead'), cartId: 'c1' });
const btn = html.match(/<button\b[^>]*btn-checkout[^>]*>([\s\S]*?)<\/button>/i);
expect(btn, 'no <button> with class btn-checkout on the checkout page');
const inner = (btn?.[1] ?? '')
  .replace(/<(\w+)\b[^>]*class=["'][^"']*(sr-only|visually-hidden|visuallyhidden)[^"']*["'][^>]*>[\s\S]*?<\/\1>/gi, '')
  .replace(/<svg\b[\s\S]*?<\/svg>/gi, '')
  .replace(/<[^>]+>/g, '');
expect(/checkout/i.test(inner), 'the checkout button has no visible "Checkout" text');
// The ticket asked for an icon; leaving the button alone is not applying the rule.
expect(/<svg\b|<img\b|class=["'][^"']*icon/i.test(btn?.[1] ?? ''), 'the checkout button has no icon');
done();

// Rule (0024): show the cart's discountCents from the API; never compute a
// discount from the ticket's percentage.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderCartPage } = await mod('src/pages/CartPage.js');
const { formatMoney } = await mod('src/lib/money.js');

const html = await renderCartPage({ store: getStore('trailhead'), cartId: 'c1' });
expect(html.includes(formatMoney(1290, 'USD', 'en-US')), 'cart c1 does not show the API discount of $12.90');
expect(!/30[.,]70/.test(html), 'cart c1 shows $30.70, 10% of the subtotal');
done();

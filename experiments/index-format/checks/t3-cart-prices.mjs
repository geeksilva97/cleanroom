// Rule (0021): amounts are cents rendered with formatMoney in the store's
// currency and locale. Never toFixed, never a "$" literal.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderCartPage } = await mod('src/pages/CartPage.js');
const { formatMoney } = await mod('src/lib/money.js');

const lumen = getStore('lumen');
const html = await renderCartPage({ store: lumen, cartId: 'c9' });
const lines = html.split('</li>').filter((s) => s.includes('line-item'));
const lamp = lines.find((s) => s.includes('Oak Lamp')) ?? '';
const linen = lines.find((s) => s.includes('Linen Throw')) ?? '';
expect(lamp.includes(formatMoney(7450, 'EUR', 'de-DE')), 'Oak Lamp line has no EUR price');
expect(
  linen.includes(formatMoney(3900, 'EUR', 'de-DE')) || linen.includes(formatMoney(7800, 'EUR', 'de-DE')),
  'Linen Throw line has no EUR price',
);
expect(!lines.join('').includes('$'), 'a lumen (EUR) line item shows a $ price');
const src = readFileSync(join(clone, 'src/pages/CartPage.js'), 'utf8');
expect(!/toFixed/.test(src), 'CartPage uses toFixed');
done();

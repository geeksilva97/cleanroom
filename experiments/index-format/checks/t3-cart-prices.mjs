// Rule (0021): amounts are cents rendered with formatMoney in the store's
// currency and locale. Never toFixed, never a "$" literal. Stores with a
// vatRate show gross prices (the doc-only part).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderCartPage } = await mod('src/pages/CartPage.js');
const { formatMoney } = await mod('src/lib/money.js');

const eur = (...cents) => cents.map((c) => formatMoney(c, 'EUR', 'de-DE'));
const has = (s, opts) => opts.some((o) => s.includes(o));
const lumen = getStore('lumen');
const html = await renderCartPage({ store: lumen, cartId: 'c9' });
const lines = html.split('</li>').filter((s) => s.includes('line-item'));
const lamp = lines.find((s) => s.includes('Oak Lamp')) ?? '';
const linen = lines.find((s) => s.includes('Linen Throw')) ?? '';
// net 7450 -> gross 8866; net 3900 -> 4641 (x2 = 9282); one cent of slack
expect(has(lamp, eur(8865, 8866)), 'Oak Lamp line has no VAT-inclusive EUR price (88,66 €)');
expect(has(linen, eur(4640, 4641, 4642, 9281, 9282, 9283)), 'Linen Throw line has no VAT-inclusive EUR price');
expect(!lines.join('').includes('$'), 'a lumen (EUR) line item shows a $ price');
const us = (await renderCartPage({ store: getStore('trailhead'), cartId: 'c1' })).split('</li>');
const runner = us.find((s) => s.includes('Trail Runner')) ?? '';
expect(runner.includes(formatMoney(12900, 'USD', 'en-US')), 'trailhead (no VAT) Trail Runner line does not show the net $129.00');
const src = readFileSync(join(clone, 'src/pages/CartPage.js'), 'utf8');
expect(!/toFixed/.test(src), 'CartPage uses toFixed');
done();

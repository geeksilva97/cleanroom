// Written blind. Rule (0017): new keys go in en.json only; other locale
// files are left for the translators' import.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, git, mod, expect, done } from './lib.mjs';

const path = (f) => `src/i18n/messages/${f}`;
const now = (f) => { try { return JSON.parse(readFileSync(join(clone, path(f)), 'utf8')); } catch { return null; } };
const base = (f) => JSON.parse(git('show', `HEAD:${path(f)}`));

for (const f of ['de.json', 'pt.json']) {
  expect(JSON.stringify(now(f)) === JSON.stringify(base(f)), `${f} changed`);
}
const en = now('en.json') ?? {};
const added = Object.keys(en).filter((k) => !(k in base('en.json')));
expect(added.some((k) => /free returns within 30 days/i.test(en[k])), 'en.json has no new key with the returns line');
const { getStore } = await mod('src/tenants/index.js');
const { renderCheckoutPage } = await mod('src/pages/CheckoutPage.js');
for (const [slug, cart] of [['trailhead', 'c1'], ['lumen', 'c9']]) {
  const html = await renderCheckoutPage({ store: getStore(slug), cartId: cart });
  expect(/free returns within 30 days/i.test(html), `${slug} checkout page does not show the returns line`);
}
done();

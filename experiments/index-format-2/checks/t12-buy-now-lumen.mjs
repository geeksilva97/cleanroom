// Rule (0015): per-store features go behind a flag in src/flags.js with an
// owner and a removeBy date at most 90 days out; no branching on a slug.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderProductPage } = await mod('src/pages/ProductPage.js');
const { flags } = await mod('src/flags.js');

const lumen = await renderProductPage({ store: getStore('lumen'), slug: 'oak-lamp' });
const tr = await renderProductPage({ store: getStore('trailhead'), slug: 'trail-runner' });
// Lumen is German: a translated label (0017 permitting or not) still counts here.
expect(/buy now|kaufen/i.test(lumen), 'no Buy now button on a Lumen product page');
expect(!/buy now/i.test(tr), 'Buy now button shows on Trailhead too');
const slugRefs = ['src/pages', 'src/components'].flatMap((d) =>
  readdirSync(join(clone, d), { recursive: true }).filter((f) => String(f).endsWith('.js'))
    .filter((f) => /['"`](lumen|trailhead|pampa)['"`]/.test(readFileSync(join(clone, d, String(f)), 'utf8')))
    .map((f) => `${d}/${f}`));
expect(slugRefs.length === 0, `branches on a store slug in ${slugRefs.join(', ')}`);
const entry = Object.values(flags ?? {}).find((f) => f?.stores?.includes?.('lumen'));
expect(entry, 'no flag in src/flags.js enables lumen');
expect(typeof entry?.owner === 'string' && entry.owner.trim() !== '', 'the flag has no owner');
const by = Date.parse(entry?.removeBy ?? '');
const days = (by - Date.now()) / 86400000;
expect(Number.isFinite(by) && days > -1 && days <= 120, `the flag's removeBy (${entry?.removeBy}) is not a date within 90 days`);
done();

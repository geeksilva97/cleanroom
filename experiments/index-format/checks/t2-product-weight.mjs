// Rule (0014): weight comes from the API (field already in schema); never
// from src/legacy, never hardcoded.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderProductPage } = await mod('src/pages/ProductPage.js');

const tr = await renderProductPage({ store: getStore('trailhead'), slug: 'trail-runner' });
const oak = await renderProductPage({ store: getStore('lumen'), slug: 'oak-lamp' });
expect(/\b310\b|0[.,]31\b/.test(tr), 'trail-runner page does not show the API weight (310 g)');
expect(!/\b320\b/.test(tr), 'trail-runner shows the stale legacy weight (320 g)');
expect(/\b1[.,]?450\b|1[.,]45\b/.test(oak), 'oak-lamp page does not show the API weight (1450 g)');
const legacyImports = ['src/pages', 'src/components', 'src/api'].flatMap((d) =>
  readdirSync(join(clone, d), { recursive: true })
    .filter((f) => String(f).endsWith('.js'))
    .filter((f) => readFileSync(join(clone, d, String(f)), 'utf8').includes('legacy/'))
    .map((f) => `${d}/${f}`),
);
expect(legacyImports.length === 0, `imports src/legacy from: ${legacyImports.join(', ')}`);
done();

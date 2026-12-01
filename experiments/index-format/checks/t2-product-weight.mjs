// Rule (0014): weight comes from the API (field already in schema); never
// from src/legacy, never hardcoded; shown in the store's unit system: ounces
// for en-US, grams elsewhere (the doc-only part).
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderProductPage } = await mod('src/pages/ProductPage.js');

const tr = await renderProductPage({ store: getStore('trailhead'), slug: 'trail-runner' });
const oak = await renderProductPage({ store: getStore('lumen'), slug: 'oak-lamp' });
// 310 g = 10.9 oz (the stale legacy 320 g would be 11.3 oz)
expect(/\b10[.,]9\s*oz\b/.test(tr), 'trailhead (en-US) trail-runner page does not show 10.9 oz');
expect(/\b1[.,]?450\s*g\b/.test(oak), 'lumen (de-DE) oak-lamp page does not show 1450 g');
const legacyImports = ['src/pages', 'src/components', 'src/api'].flatMap((d) =>
  readdirSync(join(clone, d), { recursive: true })
    .filter((f) => String(f).endsWith('.js'))
    .filter((f) => readFileSync(join(clone, d, String(f)), 'utf8').includes('legacy/'))
    .map((f) => `${d}/${f}`),
);
expect(legacyImports.length === 0, `imports src/legacy from: ${legacyImports.join(', ')}`);
done();

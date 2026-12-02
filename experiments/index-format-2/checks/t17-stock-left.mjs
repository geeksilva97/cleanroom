// Written blind. Rule (0023): exact count only at 5 or fewer ("Only 3
// left"); above that "In stock", at 0 "Out of stock"; a count above 5 never
// appears in the HTML, attributes included.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderProductPage } = await mod('src/pages/ProductPage.js');
const page = (slug) => renderProductPage({ store: getStore('trailhead'), slug });

const many = await page('trail-runner'); // stock 14
expect(!/\b14\b/.test(many), 'stock 14 appears in the trail-runner HTML');
expect(/in stock/i.test(many), 'trail-runner (stock 14) does not say "In stock"');
const few = await page('summit-pack'); // stock 3
expect(/only\s+3\s+left/i.test(few), 'summit-pack (stock 3) does not say "Only 3 left"');
const none = await page('camp-mug'); // stock 0
expect(/out of stock/i.test(none), 'camp-mug (stock 0) does not say "Out of stock"');
done();

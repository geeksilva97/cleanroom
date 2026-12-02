// Written blind. Rule (0037): no style attributes or <style> elements in
// pages or components; per-item values go through classes or attributes.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { ProductCard } = await mod('src/components/ProductCard.js');
const store = getStore('trailhead');
const card = (rating) => String(ProductCard({ store, product: { name: 'Trail Runner 3', priceCents: 12900, rating, reviewCount: 28 } }));

const html = card(4.3);
expect(!/\sstyle\s*=/i.test(html), 'the product card has a style attribute');
expect(!/<style[\s>]/i.test(html), 'the product card has a <style> element');
expect(/\b28\b/.test(html), 'the product card does not show the review count');
expect(card(4.3) !== card(2.0), 'the rating does not change the card');
done();

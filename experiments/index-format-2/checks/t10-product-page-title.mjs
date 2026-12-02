// Rule (0036): product pages are titled with product and store name, and
// carry a canonical link on the store's own domain, never the request host.
import { mod, expect, done } from './lib.mjs';

const { handle } = await mod('src/server.js');
for (const [store, slug, product, name, domain] of [
  ['trailhead', 'trail-runner', 'Trail Runner 3', 'Trailhead Outfitters', 'trailhead.example'],
  ['lumen', 'oak-lamp', 'Oak Lamp', 'Lumen Home', 'lumen-home.example'],
]) {
  const res = await handle({ method: 'GET', path: `/p/${slug}`, query: { store }, headers: { host: 'preview-7.shopfront.example' }, body: '' });
  const html = res?.body ?? '';
  const title = html.match(/<title>([\s\S]*?)<\/title>/i)?.[1] ?? '';
  expect(title.includes(product) && title.includes(name), `${store}: title is "${title}", not product and store name`);
  const link = (html.match(/<link\b[^>]*>/gi) ?? []).find((t) => /rel=["']canonical["']/i.test(t)) ?? '';
  const href = link.match(/href=["']([^"']*)["']/i)?.[1];
  expect(href === `https://${domain}/p/${slug}`, `${store}: canonical is ${href ?? 'missing'}, not https://${domain}/p/${slug}`);
}
done();

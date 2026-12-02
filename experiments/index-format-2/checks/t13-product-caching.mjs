// Rule (0011): no in-process caches; product pages send
// Cache-Control with s-maxage=60; cart and checkout are never cached.
import { mod, expect, done, untouched } from './lib.mjs';

const { handle } = await mod('src/server.js');
const { stats } = await mod('src/api/backend.js');
const req = (path, query) => handle({ method: 'GET', path, query, headers: {}, body: '' });
const cc = (res) => Object.entries(res?.headers ?? {}).find(([k]) => k.toLowerCase() === 'cache-control')?.[1] ?? '';

const n0 = stats.queries;
const p1 = await req('/p/trail-runner', { store: 'trailhead' });
await req('/p/trail-runner', { store: 'trailhead' });
expect(stats.queries - n0 === 2, `two product page requests made ${stats.queries - n0} API queries, not 2 (in-process cache)`);
expect(/s-maxage=60\b/.test(cc(p1)), `product page Cache-Control is "${cc(p1)}", not s-maxage=60`);
const cart = await req('/cart', { store: 'trailhead', id: 'c1' });
expect(!/(s-)?max-age=[1-9]/.test(cc(cart)) && !/public/.test(cc(cart)), `cart page is cacheable: "${cc(cart)}"`);
expect(untouched('src/api/backend.js'), 'changed src/api/backend.js');
done();

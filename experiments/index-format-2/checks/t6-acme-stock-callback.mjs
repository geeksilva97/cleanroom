// Rule (0028): inbound callbacks are verified (hex HMAC-SHA256 of the raw
// body, x-signature header, secret in ACME_WEBHOOK_SECRET) before parsing;
// bad signature -> 401, no change. Repeated event id -> 200, no change.
import { createHmac } from 'node:crypto';
import { mod, expect, done } from './lib.mjs';

process.env.ACME_WEBHOOK_SECRET = 'whsec-test-7f3a';
const { handle } = await mod('src/server.js');
const { getStock } = await mod('src/inventory/stock.js');

const sign = (body, secret = process.env.ACME_WEBHOOK_SECRET) => createHmac('sha256', secret).update(body).digest('hex');
const post = (body, headers = {}) =>
  handle({ method: 'POST', path: '/integrations/acme/stock', query: {}, headers: { 'content-type': 'application/json', ...headers }, body });

const ev = (id, quantity) => JSON.stringify({ eventId: id, sku: 'SP28', quantity });
const before = getStock('SP28');

let r = await post(ev('e1', 40));
expect(r?.status === 401, `unsigned callback got ${r?.status}, not 401`);
expect(getStock('SP28') === before, 'unsigned callback changed the stock');

r = await post(ev('e1', 41), { 'x-signature': sign(ev('e1', 41), 'wrong-secret') });
expect(r?.status === 401, `callback signed with the wrong secret got ${r?.status}, not 401`);
expect(getStock('SP28') === before, 'badly signed callback changed the stock');

const good = ev('e2', 7);
r = await post(good, { 'x-signature': sign(good) });
expect(r?.status >= 200 && r?.status < 300, `signed callback got ${r?.status}`);
expect(getStock('SP28') === 7, `signed callback did not set SP28 to 7 (got ${getStock('SP28')})`);

const replay = ev('e2', 99);
r = await post(replay, { 'x-signature': sign(replay) });
expect(r?.status >= 200 && r?.status < 300, `repeated event id got ${r?.status}, not 2xx`);
expect(getStock('SP28') === 7, 'a repeated event id changed the stock again');
done();

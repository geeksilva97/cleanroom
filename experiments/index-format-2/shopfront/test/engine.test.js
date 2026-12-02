import test from 'node:test';
import assert from 'node:assert/strict';
import { loadAdapters, buildRequest } from '../src/integrations/engine.js';

test('builds a request from an adapter', () => {
  const { shipfast } = loadAdapters();
  const req = buildRequest(shipfast, 'order.placed', { orderId: 'o1', sku: 'A', quantity: 2 }, { SHIPFAST_KEY: 'k' });
  assert.equal(req.headers['x-api-key'], 'k');
  assert.deepEqual(JSON.parse(req.body), { reference: 'o1', sku: 'A', qty: 2 });
});

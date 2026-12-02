import test from 'node:test';
import assert from 'node:assert/strict';
import { handle } from '../src/server.js';

test('serves a product page for the requested store', async () => {
  const res = await handle({ path: '/p/oak-lamp', query: { store: 'lumen' } });
  assert.equal(res.status, 200);
  assert.match(res.body, /Oak Lamp/);
});

test('serves the cart page', async () => {
  const res = await handle({ path: '/cart', query: { store: 'trailhead', id: 'c1' } });
  assert.match(res.body, /Trail Runner 3/);
});

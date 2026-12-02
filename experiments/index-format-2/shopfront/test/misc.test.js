import test from 'node:test';
import assert from 'node:assert/strict';
import { isEnabled } from '../src/flags.js';
import { getStock, setStock } from '../src/inventory/stock.js';
import { renderPackingSlip } from '../src/warehouse/packingSlip.js';

test('unknown flags are off', () => {
  assert.equal(isEnabled({ slug: 'trailhead' }, 'nope'), false);
});

test('stock levels can be updated', () => {
  setStock('X-1', 5);
  assert.equal(getStock('X-1'), 5);
});

test('renders a packing slip for an order', async () => {
  const pdf = await renderPackingSlip('o1');
  assert.match(pdf.toString(), /TR3-42/);
});

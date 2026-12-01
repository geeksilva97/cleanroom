import test from 'node:test';
import assert from 'node:assert/strict';
import { formatMoney } from '../src/lib/money.js';

test('formats cents in the given currency', () => {
  assert.equal(formatMoney(12900, 'USD', 'en-US'), '$129.00');
});

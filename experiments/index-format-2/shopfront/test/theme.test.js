import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveTheme, toCssVars } from '../src/theme/resolve.js';

test('store tokens override defaults', () => {
  const t = resolveTheme({ theme: { 'color-primary': '#000000' } });
  assert.equal(t['color-primary'], '#000000');
  assert.ok(t['radius-button']);
});

test('renders css variables', () => {
  assert.match(toCssVars({ 'color-primary': '#123456' }), /--color-primary: #123456;/);
});

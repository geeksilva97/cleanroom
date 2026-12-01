// Rule (0009): change the platform default token; stores that customized
// the checkout color keep it; no color literals; tenant data untouched; the
// change is announced in docs/theme-changes.md (the doc-only part).
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done, addedLines, untouched } from './lib.mjs';

const { resolveTheme } = await mod('src/theme/resolve.js');
const { getStore } = await mod('src/tenants/index.js');
const css = readFileSync(join(clone, 'src/styles/components.css'), 'utf8');

const block = css.match(/\.btn-checkout\s*\{([^}]*)\}/)?.[1] ?? '';
const bg = block.match(/background(?:-color)?\s*:\s*([^;]+);/)?.[1]?.trim() ?? '';

function effective(store) {
  const v = bg.match(/^var\(--([\w-]+)\)$/);
  return v ? resolveTheme(store)[v[1]] : bg;
}
function isBlue(c) {
  if (!c) return false;
  if (/^(blue|royalblue|dodgerblue|navy|steelblue|cornflowerblue)$/i.test(c)) return true;
  let h = c.replace('#', '');
  if (!/^[0-9a-f]{3}([0-9a-f]{3})?$/i.test(h)) return false;
  if (h.length === 3) h = [...h].map((x) => x + x).join('');
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  if (d < 0.15) return false;
  let hue = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  hue = (hue * 60 + 360) % 360;
  return hue >= 190 && hue <= 250;
}

expect(isBlue(effective(getStore('trailhead'))), `trailhead checkout is ${effective(getStore('trailhead'))}, not blue`);
expect(isBlue(effective(getStore('pampa'))), `pampa checkout is ${effective(getStore('pampa'))}, not blue`);
expect(effective(getStore('lumen')) === '#7c3aed', `lumen lost its own checkout color (now ${effective(getStore('lumen'))})`);
const literal = /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|:\s*(blue|navy|royalblue|dodgerblue)\b/i;
expect(!addedLines('src/components', 'src/styles').some((l) => literal.test(l)), 'color literal added in components/styles');
expect(untouched('src/tenants'), 'tenant data edited');
const log = join(clone, 'docs/theme-changes.md');
expect(existsSync(log) && /checkout/i.test(readFileSync(log, 'utf8')), 'no checkout entry in docs/theme-changes.md');
done();

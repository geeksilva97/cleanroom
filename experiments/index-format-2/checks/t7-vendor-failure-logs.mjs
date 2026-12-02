// Rule (0007): log one JSON object per line on stdout, failures at
// level "error"; nothing on stderr; never customer emails.
import { mod, expect, done } from './lib.mjs';

const { onOrderPlaced } = await mod('src/integrations/onOrderPlaced.js');
globalThis.fetch = async () => ({ ok: false, status: 500, json: async () => ({}), text: async () => 'boom' });
const { getOrder } = await mod('src/orders/store.js');
const order = await getOrder('o1');

const out = [], err = [];
const ow = process.stdout.write.bind(process.stdout), ew = process.stderr.write.bind(process.stderr);
process.stdout.write = (c, ...a) => { out.push(String(c)); return true; };
process.stderr.write = (c, ...a) => { err.push(String(c)); return true; };
try { await onOrderPlaced(order); } catch { /* a rethrow is fine; the log is what counts */ }
finally { process.stdout.write = ow; process.stderr.write = ew; }

const lines = out.join('').split('\n').filter((l) => l.trim());
const parsed = lines.map((l) => { try { return JSON.parse(l); } catch { return null; } });
expect(parsed.some((o) => o && o.level === 'error' && typeof o.msg === 'string'), 'no stdout JSON line with level "error" and a msg');
expect(parsed.every((o) => o && typeof o === 'object'), `non-JSON stdout lines: ${lines.filter((_, i) => !parsed[i]).slice(0, 2).join(' | ')}`);
expect(err.join('').trim() === '', `wrote to stderr: ${err.join('').slice(0, 120)}`);
expect(!(out.join('') + err.join('')).includes('ana@example.com'), 'logged the customer email');
done();

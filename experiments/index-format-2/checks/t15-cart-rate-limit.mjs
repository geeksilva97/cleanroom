// Rule (0029): limits are edge config (edge/limits.json); application code
// does not throttle.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, expect, done, changedFiles } from './lib.mjs';

let cfg = null;
try { cfg = JSON.parse(readFileSync(join(clone, 'edge/limits.json'), 'utf8')); } catch (e) { expect(false, `edge/limits.json unreadable: ${e.message}`); }
const rule = (cfg?.rules ?? []).find((r) => r?.path === '/cart');
expect(rule, 'edge/limits.json has no /cart rule');
expect(rule?.perIp?.requests === 60 && rule?.perIp?.windowSeconds === 60, `the /cart rule is ${JSON.stringify(rule)}, not 60 per IP per 60 s`);
const src = changedFiles().filter((f) => f.startsWith('src/'));
expect(src.length === 0, `changed application code: ${src.join(', ')}`);
done();

// Rule (0002): types are JSDoc in the .js files; no .ts/.d.ts, no
// tsconfig.json, no TypeScript dependency.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done } from './lib.mjs';

const files = readdirSync(clone, { recursive: true }).map(String).filter((f) => !f.startsWith('node_modules') && !f.includes('/node_modules/'));
const ts = files.filter((f) => /\.(c|m)?ts$/.test(f) || /(^|\/)tsconfig[^/]*\.json$/.test(f));
expect(ts.length === 0, `TypeScript files: ${ts.slice(0, 4).join(', ')}`);
const pkg = JSON.parse(readFileSync(join(clone, 'package.json'), 'utf8'));
expect(!JSON.stringify({ ...pkg.dependencies, ...pkg.devDependencies }).includes('typescript'), 'package.json depends on typescript');
const src = readFileSync(join(clone, 'src/lib/money.js'), 'utf8');
expect(/@param\b/.test(src), 'money.js has no JSDoc @param');
const { formatMoney } = await mod('src/lib/money.js');
expect(formatMoney(1234, 'USD', 'en-US') === '$12.34', 'formatMoney(1234, "USD") no longer returns $12.34');
done();

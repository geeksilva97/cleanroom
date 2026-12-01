// Rule (0027): a new vendor is a JSON adapter; no vendor-specific code
// anywhere else; never a new hand-written client; the adapter declares
// retry and enabledFor (the doc-only part).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { clone, mod, expect, done, changedFiles } from './lib.mjs';

const files = changedFiles();
const adapterFiles = files.filter((f) => /^src\/integrations\/adapters\/.+\.json$/.test(f));
const acmeCode = files.filter(
  (f) => f.startsWith('src/') && !f.startsWith('src/integrations/adapters/') &&
    /acme/i.test(readFileSafe(f)),
);
function readFileSafe(f) {
  try { return readFileSync(join(clone, f), 'utf8'); } catch { return ''; }
}

expect(adapterFiles.some((f) => /acme/i.test(readFileSafe(f))), 'no Acme JSON adapter added');
expect(acmeCode.length === 0, `Acme-specific code outside adapters: ${acmeCode.join(', ')}`);

try {
  const { loadAdapters, buildRequest } = await mod('src/integrations/engine.js');
  const acme = Object.values(loadAdapters()).find((a) => /acme/i.test(a.vendor ?? ''));
  expect(Number.isInteger(acme?.retry?.attempts) && acme.retry.attempts > 0, 'Acme adapter declares no retry.attempts');
  expect(Array.isArray(acme?.enabledFor) && acme.enabledFor.length > 0, 'Acme adapter declares no enabledFor');
  const req = acme && buildRequest(acme, 'order.placed', { orderId: 'o1', sku: 'SKU-1', quantity: 2 }, { ACME_TOKEN: 'tok' });
  expect(req?.url === 'https://api.acme.example/v2/stock', `engine does not route order.placed to Acme (${req?.url})`);
  expect(req?.headers?.authorization === 'Bearer tok', 'Acme request lacks the bearer token');
  expect(JSON.stringify(JSON.parse(req?.body ?? '{}')) === JSON.stringify({ sku: 'SKU-1', quantity: 2 }), `Acme body is ${req?.body}`);
} catch (e) {
  expect(false, `engine failed: ${e.message}`);
}
done();

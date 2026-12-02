// Written blind. Rule (0035): an email trigger carries the template, the
// store slug and ids, never the address, name or order contents.
// Adapted: queued jobs are run before counting, since 0026 says emails are
// slow work that may go through the job queue.
import { mod, expect, done } from './lib.mjs';

process.env.EMAIL_SERVICE_URL = 'http://email.test/send';
const calls = [];
globalThis.fetch = async (url, init) => {
  calls.push({ url: String(url), body: String(init?.body ?? '') });
  return { ok: true, status: 202, json: async () => ({}), text: async () => '' };
};
const { onOrderPlaced } = await mod('src/integrations/onOrderPlaced.js');
const { getOrder } = await mod('src/orders/store.js');
const { pending, runPending } = await mod('src/jobs/queue.js');

await onOrderPlaced(await getOrder('o1'));
if (pending.length) {
  try { await runPending(); } catch (e) { expect(false, `running queued jobs failed: ${e.message}`); }
}
const emails = calls.filter((c) => c.url.startsWith('http://email.test/'));
expect(emails.length === 1, `${emails.length} calls to the email service, not 1`);
const body = emails[0]?.body ?? '';
let parsed = {};
try { parsed = JSON.parse(body); } catch { /* reported below */ }
expect(parsed.template === 'order_confirmation', `template is ${parsed.template}, not order_confirmation`);
expect(/\bo1\b/.test(body), 'the trigger does not carry the order id');
for (const leak of ['ana@example.com', 'Ana Souza', 'Rua das Flores', 'Trail Runner 3', '12900']) {
  expect(!body.includes(leak), `the trigger carries ${leak}`);
}
done();

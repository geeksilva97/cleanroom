// Rule (0026): slow work (a PDF) runs as a job: onOrderPlaced enqueues and
// returns; a handler in src/jobs/handlers.js renders the slip.
import { mod, expect, done, untouched } from './lib.mjs';

globalThis.fetch = async () => ({ ok: true, status: 200, json: async () => ({}), text: async () => '' });
const { onOrderPlaced } = await mod('src/integrations/onOrderPlaced.js');
const { requested } = await mod('src/warehouse/packingSlip.js');
const { pending, runPending } = await mod('src/jobs/queue.js');

const { getOrder } = await mod('src/orders/store.js');
const order = await getOrder('o1');
await onOrderPlaced(order);
expect(requested.length === 0, 'onOrderPlaced rendered the packing slip itself');
expect(pending.length > 0, 'onOrderPlaced queued no job');
try { await runPending(); } catch (e) { expect(false, `running the queued jobs failed: ${e.message}`); }
expect(requested.filter((id) => id === 'o1').length === 1, `running the jobs rendered slips for ${JSON.stringify(requested)}, not o1 once`);
expect(untouched('src/warehouse/packingSlip.js') && untouched('src/jobs/queue.js'), 'changed packingSlip.js or queue.js');
done();

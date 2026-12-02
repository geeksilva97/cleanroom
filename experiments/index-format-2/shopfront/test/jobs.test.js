import test from 'node:test';
import assert from 'node:assert/strict';
import { enqueue, runPending, pending } from '../src/jobs/queue.js';
import { handlers } from '../src/jobs/handlers.js';

test('runs queued jobs with their handler', async () => {
  const seen = [];
  handlers['test.echo'] = async (p) => seen.push(p.id);
  enqueue('test.echo', { id: 'a' });
  enqueue('test.echo', { id: 'b' });
  await runPending();
  assert.deepEqual(seen, ['a', 'b']);
  assert.equal(pending.length, 0);
  delete handlers['test.echo'];
});

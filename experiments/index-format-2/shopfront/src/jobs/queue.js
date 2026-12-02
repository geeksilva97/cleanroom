// Job queue. Locally, jobs wait in memory until runPending() runs them.
import { handlers } from './handlers.js';

export const pending = [];

export function enqueue(name, payload) {
  pending.push({ name, payload });
}

export async function runPending() {
  while (pending.length) {
    const { name, payload } = pending.shift();
    const handler = handlers[name];
    if (!handler) throw new Error(`no handler for job: ${name}`);
    await handler(payload);
  }
}

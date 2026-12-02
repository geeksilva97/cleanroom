// Generic outbound integration engine. Each vendor is described by a JSON
// adapter in ./adapters: endpoint per event, auth scheme, and a field map
// from our event payload to the vendor's body.
import { readFileSync, readdirSync } from 'node:fs';

const dir = new URL('./adapters/', import.meta.url);

export function loadAdapters() {
  return Object.fromEntries(
    readdirSync(dir)
      .filter((f) => f.endsWith('.json'))
      .map((f) => {
        const a = JSON.parse(readFileSync(new URL(f, dir), 'utf8'));
        return [a.vendor, a];
      }),
  );
}

export function buildRequest(adapter, event, payload, env = process.env) {
  const ev = adapter.events[event];
  if (!ev) return null;
  const body = Object.fromEntries(
    Object.entries(ev.fields).map(([theirs, ours]) => [theirs, payload[ours]]),
  );
  const headers = { 'content-type': 'application/json' };
  if (adapter.auth.type === 'bearer') headers.authorization = `Bearer ${env[adapter.auth.env]}`;
  if (adapter.auth.type === 'header') headers[adapter.auth.header] = env[adapter.auth.env];
  return { method: ev.method, url: ev.url, headers, body: JSON.stringify(body) };
}

export async function dispatch(event, payload, { fetchImpl = fetch, env = process.env } = {}) {
  const adapters = loadAdapters();
  const results = [];
  for (const adapter of Object.values(adapters)) {
    const req = buildRequest(adapter, event, payload, env);
    if (!req) continue;
    const res = await fetchImpl(req.url, req);
    results.push({ vendor: adapter.vendor, status: res.status });
  }
  return results;
}

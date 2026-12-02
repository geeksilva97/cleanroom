// Stand-in for the GraphQL API. Like the real one, it returns only the
// fields that were asked for.
import { readFileSync } from 'node:fs';

const data = JSON.parse(readFileSync(new URL('./fixtures.json', import.meta.url), 'utf8'));

/** Queries served since start, for load tests. */
export const stats = { queries: 0 };

function pick(obj, fields) {
  return Object.fromEntries(fields.filter((f) => f in obj).map((f) => [f, obj[f]]));
}

export async function query(name, args, fields, itemFields = []) {
  stats.queries += 1;
  const tenant = data[args.store];
  if (!tenant) throw new Error(`unknown store: ${args.store}`);
  if (name === 'product') {
    const p = tenant.products.find((x) => x.slug === args.slug);
    return p ? pick(p, fields) : null;
  }
  if (name === 'cart') {
    const c = tenant.carts[args.id];
    return c ? { ...pick(c, fields), items: c.items.map((i) => pick(i, itemFields)) } : null;
  }
  throw new Error(`unknown query: ${name}`);
}

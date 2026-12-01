// Stand-in for the GraphQL API. Like the real one, it returns only the
// fields that were asked for.
import { readFileSync } from 'node:fs';

const data = JSON.parse(readFileSync(new URL('./fixtures.json', import.meta.url), 'utf8'));

function pick(obj, fields) {
  return Object.fromEntries(fields.filter((f) => f in obj).map((f) => [f, obj[f]]));
}

export async function query(name, args, fields) {
  const tenant = data[args.store];
  if (!tenant) throw new Error(`unknown store: ${args.store}`);
  if (name === 'product') {
    const p = tenant.products.find((x) => x.slug === args.slug);
    return p ? pick(p, fields) : null;
  }
  if (name === 'cart') {
    const c = tenant.carts[args.id];
    return c ? { id: c.id, items: c.items.map((i) => pick(i, fields)) } : null;
  }
  throw new Error(`unknown query: ${name}`);
}

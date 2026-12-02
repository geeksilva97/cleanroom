// Per-store feature flags: name -> { stores: [store slugs] }
export const flags = {};

export function isEnabled(store, name) {
  return flags[name]?.stores.includes(store.slug) ?? false;
}

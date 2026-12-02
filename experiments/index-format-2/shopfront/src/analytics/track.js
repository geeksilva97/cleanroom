// Server-side analytics. Locally, `sent` stands in for the collector.
export const sent = [];

export function track(name, props = {}) {
  sent.push({ name, ...props });
}

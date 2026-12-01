// Ledgerly stock level push.
export async function notifyLedgerly(order, { fetchImpl = fetch } = {}) {
  const body = order.lines.map((l) => ({ code: l.sku, change: -l.quantity }));
  await fetchImpl('https://ledgerly.example/v1/stock-levels', {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: process.env.LEDGERLY_TOKEN },
    body: JSON.stringify(body),
  });
}

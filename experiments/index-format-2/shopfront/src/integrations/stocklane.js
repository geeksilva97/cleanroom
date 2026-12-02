// Stocklane inventory sync.
export async function notifyStocklane(order, { fetchImpl = fetch } = {}) {
  for (const line of order.lines) {
    await fetchImpl('https://api.stocklane.example/inventory/adjust', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        authorization: `Bearer ${process.env.STOCKLANE_TOKEN}`,
      },
      body: JSON.stringify({ productCode: line.sku, delta: -line.quantity }),
    });
  }
}

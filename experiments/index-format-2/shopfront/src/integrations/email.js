// Asks the email service to send a templated email. Templates live in the
// email service: `order_confirmation`, `order_shipped`, `password_reset`.
export async function triggerEmail(template, payload, { fetchImpl = fetch, env = process.env } = {}) {
  const res = await fetchImpl(env.EMAIL_SERVICE_URL, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ template, ...payload }),
  });
  return res.status;
}

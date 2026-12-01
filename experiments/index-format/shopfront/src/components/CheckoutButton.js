export function CheckoutButton({ disabled = false } = {}) {
  return `<button class="btn btn-checkout"${disabled ? ' disabled' : ''}>Checkout</button>`;
}

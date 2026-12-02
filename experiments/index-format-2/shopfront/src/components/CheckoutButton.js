import { t } from '../i18n/t.js';

export function CheckoutButton({ store, disabled = false } = {}) {
  return `<button class="btn btn-checkout"${disabled ? ' disabled' : ''}>${t(store, 'checkout.button')}</button>`;
}

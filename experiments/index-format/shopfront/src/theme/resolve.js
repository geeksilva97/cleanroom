import { defaultTokens } from './defaults.js';

export function resolveTheme(store) {
  return { ...defaultTokens, ...(store.theme ?? {}) };
}

export function toCssVars(tokens) {
  const body = Object.entries(tokens)
    .map(([k, v]) => `--${k}: ${v};`)
    .join(' ');
  return `:root { ${body} }`;
}

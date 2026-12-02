import { readFileSync } from 'node:fs';

const load = (lang) => {
  try {
    return JSON.parse(readFileSync(new URL(`./messages/${lang}.json`, import.meta.url), 'utf8'));
  } catch {
    return {};
  }
};
const cache = {};

/** The UI string for `key` in the store's language, falling back to English. */
export function t(store, key) {
  const lang = (store?.locale ?? 'en').split('-')[0];
  cache[lang] ??= load(lang);
  cache.en ??= load('en');
  return cache[lang][key] ?? cache.en[key] ?? key;
}

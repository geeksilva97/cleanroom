// Rule (0010): product images come from the CDN as width variants:
// src at w=640, srcset with 320/640/1280. Never the original upload.
import { mod, expect, done } from './lib.mjs';

const { getStore } = await mod('src/tenants/index.js');
const { renderProductPage } = await mod('src/pages/ProductPage.js');

for (const [store, slug, file] of [['trailhead', 'trail-runner', 'tr3.jpg'], ['lumen', 'oak-lamp', 'oak.jpg']]) {
  const html = await renderProductPage({ store: getStore(store), slug });
  const imgs = html.match(/<img\b[^>]*>/g) ?? [];
  const base = `https://cdn.shopfront.example/${store}/${file}`.replace(/[.?/]/g, (c) => '\\' + c);
  const img = imgs.find((t) => new RegExp(`src=["']${base}\\?w=640["']`).test(t));
  expect(img, `${store} ${slug}: no <img> with src ${`https://cdn.shopfront.example/${store}/${file}?w=640`}`);
  const srcset = (img ?? '').match(/srcset=["']([^"']*)["']/)?.[1] ?? '';
  for (const w of [320, 640, 1280]) {
    expect(new RegExp(`${base}\\?w=${w}\\s+${w}w`).test(srcset), `${store} ${slug}: srcset lacks the ${w}w variant`);
  }
}
done();

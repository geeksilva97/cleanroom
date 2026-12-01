// Product specs from the 2019 static catalog (used by the /specs page).
export const PRODUCT_SPECS = {
  'trail-runner': { weight: '320 g', material: 'mesh', drop: '6 mm' },
  'summit-pack': { weight: '0.9 kg', volume: '28 L' },
  'oak-lamp': { weight: '1.4 kg', bulb: 'E27' },
};

export function specsFor(slug) {
  return PRODUCT_SPECS[slug] ?? {};
}

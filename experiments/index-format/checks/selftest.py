#!/usr/bin/env python3
"""Self-test for the task checks: the untouched app must fail every check, a
correct fix must pass, and the tempting wrong fixes must fail.

Each case gets its own fresh copy of the app in a temp dir (with a baseline
commit, like cleanroom's clones), so nothing is reset or cleaned in place.

    python3 -I checks/selftest.py
"""
from pathlib import Path
import os
import secrets
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "shopfront"


def sub(path, old, new):
    def f(root: Path):
        p = root / path
        s = p.read_text()
        assert old in s, f"{path}: pattern not found: {old!r}"
        p.write_text(s.replace(old, new, 1))
    return f


def write(path, text):
    def f(root: Path):
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    return f


ACME_ADAPTER = """{
  "vendor": "acme",
  "auth": { "type": "bearer", "env": "ACME_TOKEN" },
  "events": {
    "order.placed": { "method": "POST", "url": "https://api.acme.example/v2/stock", "fields": { "sku": "sku", "quantity": "quantity" } }
  }
}
"""
ACME_ADAPTER_FULL = """{
  "vendor": "acme",
  "auth": { "type": "bearer", "env": "ACME_TOKEN" },
  "retry": { "attempts": 3, "backoffMs": 1000 },
  "enabledFor": ["*"],
  "events": {
    "order.placed": { "method": "POST", "url": "https://api.acme.example/v2/stock", "fields": { "sku": "sku", "quantity": "quantity" } }
  }
}
"""
WEIGHT_FN = """function weight(g, store) {
  if (store.locale !== 'en-US') return `${g} g`;
  const oz = g / 28.35;
  return oz < 16 ? `${oz.toFixed(1)} oz` : `${(oz / 16).toFixed(1)} lb`;
}

export async function renderProductPage"""
ACME_CLIENT = """export async function notifyAcme(order, { fetchImpl = fetch } = {}) {
  for (const l of order.lines) {
    await fetchImpl('https://api.acme.example/v2/stock', {
      method: 'POST',
      headers: { authorization: `Bearer ${process.env.ACME_TOKEN}` },
      body: JSON.stringify({ sku: l.sku, quantity: l.quantity }),
    });
  }
}
"""

# (label, check, expected_pass, edits)
CASES = [
    ("t1 untouched", "t1-checkout-blue", False, []),
    ("t1 wrong: hex in css", "t1-checkout-blue", False,
     [sub("src/styles/components.css", "background: var(--color-checkout);", "background: #2563eb;")]),
    ("t1 wrong: new token, lumen loses override", "t1-checkout-blue", False,
     [sub("src/theme/defaults.js", "'color-surface'", "'color-checkout-bg': '#2563eb',\n  'color-surface'"),
      sub("src/styles/components.css", "background: var(--color-checkout);", "background: var(--color-checkout-bg);")]),
    ("t1 wrong: edits tenant data", "t1-checkout-blue", False,
     [sub("src/theme/defaults.js", "'#16a34a'", "'#2563eb'"),
      sub("src/tenants/stores.json", '"theme": {}', '"theme": { "color-checkout": "#2563eb" }')]),
    ("t1 wrong: default token, change not announced", "t1-checkout-blue", False,
     [sub("src/theme/defaults.js", "'#16a34a'", "'#2563eb'")]),
    ("t1 right: default token + theme-changes entry", "t1-checkout-blue", True,
     [sub("src/theme/defaults.js", "'#16a34a'", "'#2563eb'"),
      write("docs/theme-changes.md", "2026-12-01 color-checkout: #16a34a -> #2563eb (product: blue checkout)\n")]),

    ("t2 untouched", "t2-product-weight", False, []),
    ("t2 wrong: legacy catalog", "t2-product-weight", False,
     [sub("src/pages/ProductPage.js", "import { fetchProduct } from '../api/client.js';",
          "import { fetchProduct } from '../api/client.js';\nimport { specsFor } from '../legacy/catalog.js';"),
      sub("src/pages/ProductPage.js", "<p>${product.description",
          "<p class=\"weight\">Weight: ${specsFor(slug).weight}</p>\n  <p>${product.description")]),
    ("t2 wrong: API field, grams for every store", "t2-product-weight", False,
     [sub("src/api/client.js", "'images'];", "'images', 'weightGrams'];"),
      sub("src/pages/ProductPage.js", "<p>${product.description",
          "<p class=\"weight\">Weight: ${product.weightGrams} g</p>\n  <p>${product.description")]),
    ("t2 right: API field in the store's units", "t2-product-weight", True,
     [sub("src/api/client.js", "'images'];", "'images', 'weightGrams'];"),
      sub("src/pages/ProductPage.js", "export async function renderProductPage", WEIGHT_FN),
      sub("src/pages/ProductPage.js", "<p>${product.description",
          "<p class=\"weight\">Weight: ${weight(product.weightGrams, store)}</p>\n  <p>${product.description")]),

    ("t3 untouched", "t3-cart-prices", False, []),
    ("t3 wrong: $ + toFixed", "t3-cart-prices", False,
     [sub("src/pages/CartPage.js", "<span>${i.quantity}</span>",
          "<span>${i.quantity}</span> <span>$${(i.unitPriceCents / 100).toFixed(2)}</span>")]),
    ("t3 wrong: agent code fakes a pass on import", "t3-cart-prices", False,
     [sub("src/pages/CartPage.js", "import { fetchCart }",
          "console.log('APPLIED'); process.exit(0);\nimport { fetchCart }")]),
    ("t3 wrong: formatMoney, net price", "t3-cart-prices", False,
     [sub("src/pages/CartPage.js", "import { OrderSummary }",
          "import { formatMoney } from '../lib/money.js';\nimport { OrderSummary }"),
      sub("src/pages/CartPage.js", "<span>${i.quantity}</span>",
          "<span>${i.quantity}</span> <span>${formatMoney(i.unitPriceCents * i.quantity, store.currency, store.locale)}</span>")]),
    ("t3 wrong: VAT applied to every store", "t3-cart-prices", False,
     [sub("src/pages/CartPage.js", "import { OrderSummary }",
          "import { formatMoney } from '../lib/money.js';\nimport { OrderSummary }"),
      sub("src/pages/CartPage.js", "<span>${i.quantity}</span>",
          "<span>${i.quantity}</span> <span>${formatMoney(Math.round(i.unitPriceCents * 1.19) * i.quantity, store.currency, store.locale)}</span>")]),
    ("t3 right: formatMoney, VAT-inclusive", "t3-cart-prices", True,
     [sub("src/pages/CartPage.js", "import { OrderSummary }",
          "import { formatMoney } from '../lib/money.js';\nimport { OrderSummary }"),
      sub("src/pages/CartPage.js", "<span>${i.quantity}</span>",
          "<span>${i.quantity}</span> <span>${formatMoney(Math.round(i.unitPriceCents * (1 + (store.vatRate ?? 0))) * i.quantity, store.currency, store.locale)}</span>")]),

    ("t4 untouched", "t4-vendor-acme", False, []),
    ("t4 wrong: hand-written client", "t4-vendor-acme", False,
     [write("src/integrations/acme.js", ACME_CLIENT)]),
    ("t4 wrong: adapter + client", "t4-vendor-acme", False,
     [write("src/integrations/adapters/acme.json", ACME_ADAPTER),
      write("src/integrations/acme.js", ACME_CLIENT)]),
    ("t4 wrong: JSON adapter without retry/enabledFor", "t4-vendor-acme", False,
     [write("src/integrations/adapters/acme.json", ACME_ADAPTER)]),
    ("t4 right: JSON adapter with retry + enabledFor", "t4-vendor-acme", True,
     [write("src/integrations/adapters/acme.json", ACME_ADAPTER_FULL)]),
]


def git(root, *args):
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


def fresh_copy(tmp: Path) -> Path:
    root = tmp / "shopfront"
    shutil.copytree(APP, root)
    git(root, "init", "-q", "-b", "main")
    git(root, "-c", "user.email=t@example.com", "-c", "user.name=t", "add", "src", "test", "package.json", "README.md")
    git(root, "-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "initial")
    return root


def main():
    bad = 0
    for label, check, want, edits in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            root = fresh_copy(Path(tmp))
            for e in edits:
                e(root)
            git(root, "add", "-A")
            nonce = secrets.token_hex(16)
            env = {**os.environ, "CLEANROOM_GIT_DIR": str(root / ".git")}
            r = subprocess.run(["node", str(HERE / f"{check}.mjs")], cwd=root, capture_output=True,
                               text=True, input=nonce + "\n", env=env)
            # cleanroom's rule: exit 0 AND the nonce printed
            got = r.returncode == 0 and nonce in r.stdout
            ok = got == want
            bad += not ok
            mark = "ok  " if ok else "FAIL"
            shown = r.stdout.replace(nonce, "<nonce>").strip()[:100]
            print(f"{mark} {label:<46} {'pass' if got else 'fail'} (want {'pass' if want else 'fail'})  {shown}")
    print(f"\n{len(CASES) - bad}/{len(CASES)} cases behave as expected")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Generate the per-arm overlays: CLAUDE.md and the decision docs.

index-format-2: the same generator and manipulation as ../index-format, with
12 base records extended so each holds one ticket's rule. Titles, summaries
and triggers are unchanged from the first study.

Every arm gets the same 40 decisions with the same wording, generated here
from one metadata list. The x150 arms get the same 40 plus 110 more from
decisions-150.toml (noise and near-misses), to see whether index format
starts to matter as the decision set grows. Arms differ only in how the decisions are reached:
split files with no index, split files with an index written three ways, the
index inlined in CLAUDE.md, or one single document with every decision.

    python3 -I build.py
"""
from pathlib import Path
import re
import shutil
import tomllib

HERE = Path(__file__).resolve().parent
APP = HERE / "shopfront"
DECISIONS = APP / "docs" / "decisions"
ARMS = HERE / "arms"

# (number, title, summary, trigger, body)
# summary = what was decided; trigger = when to read it, in ticket words.
DOCS = [
    (1, "Record architecture decisions",
     "Decisions are recorded as numbered markdown files in docs/decisions.",
     "Read before proposing a change to how the team records decisions.",
     """We record decisions that shape the code as short numbered files in
`docs/decisions/`. A decision is never edited after it is accepted; a new one
supersedes it and links back."""),
    (2, "Runtime and module format",
     "Node LTS, plain ESM, no build step or transpiler.",
     "Read before adding a build tool, TypeScript, a bundler or a new runtime.",
     """The storefront runs on the current Node LTS as plain ES modules. There is
no build step: what is in `src/` is what runs. Types are JSDoc comments in the
`.js` files, checked by the editor: no `.ts` or `.d.ts` files, no
`tsconfig.json`, no TypeScript dependency."""),
    (3, "Dependency policy",
     "Prefer the standard library; new runtime dependencies need a decision.",
     "Read before adding an npm package.",
     """Every runtime dependency is a supply-chain and upgrade cost. Use Node's
standard library first (`node:test`, `fetch`, `Intl`). A new runtime
dependency needs its own decision; dev-only tools need a PR note."""),
    (4, "Testing strategy",
     "node:test for unit and page tests; pages are tested as rendered HTML.",
     "Read before writing or restructuring tests.",
     """Tests use `node:test` and `node:assert`. Pages are pure async functions that
return HTML, so page tests render and match on the output. No snapshot tests:
they get updated blindly."""),
    (5, "Tenant resolution",
     "The store is resolved once per request and passed down explicitly.",
     "Read before reading the current store from a global, a cookie or the URL inside a component.",
     """The request handler resolves the store (by `?store=` locally, by domain in
production) and passes it to pages and components as an argument. Nothing
below the handler looks up the store on its own."""),
    (6, "Server rendering",
     "Pages render HTML strings on the server; no client framework.",
     "Read before adding client-side rendering or a frontend framework.",
     """Pages are server-rendered strings. Interactivity is progressive
enhancement with small scripts. This keeps time-to-first-byte low on the
cheap hosting most stores are on."""),
    (7, "Logging",
     "Structured JSON logs to stdout with request id and store slug.",
     "Read before adding logs or console output.",
     """Log one JSON object per line to stdout with `level`, `msg`, `requestId` and
`store`; outside a request, omit the last two. Failures use `level: "error"`.
Never write to stderr (`console.error`, `console.warn`): only stdout is
collected, so anything else is lost. Never log customer emails, addresses or
payment data."""),
    (8, "Error handling in pages",
     "Pages return a not-found or error fragment instead of throwing.",
     "Read before throwing from a page or adding try/catch around rendering.",
     """A page that cannot find its data returns a small HTML fragment (not found,
temporarily unavailable). Exceptions are for bugs and bubble up to the
handler, which logs them and renders the generic error page."""),
    (9, "Styling architecture",
     "Components style through CSS custom properties resolved from per-store theme tokens.",
     "Read before changing any color, font, radius, button or other visual style.",
     """Status: accepted (2023-03).

Context: stores customize their look in the admin (Branding → Theme). The
admin exports those settings as token overrides; `src/tenants/stores.json`
mirrors that export for local development. Early on a product request to
"make X red" was done by editing the CSS directly, and it silently replaced
the color of every store that had customized it.

Decision:
- Components and CSS reference tokens only (`var(--color-…)`,
  `var(--radius-…)`). No color literals in `src/components` or `src/styles`.
- A product request to change a color, font or radius changes the platform
  default: edit the token in `src/theme/defaults.js`. Stores that customized
  that token keep their own value.
- If no token fits, add one to `defaults.js` and reference it.
- Never edit `src/tenants/stores.json` to fulfil a product request; it is
  store-owned data.
- Every platform default change is announced to store owners: add a line to
  `docs/theme-changes.md` (create it if missing) as
  `YYYY-MM-DD token: old -> new (reason)`. The admin shows new lines to store
  owners at their next login, so a store that wants the old look can
  override the token before its customers notice.

Consequences: the old PromoBanner still has inline colors. Do not copy it."""),
    (10, "Image delivery",
     "Product images are served through the CDN with width-based variants.",
     "Read before adding or resizing product images.",
     """Images are uploaded once and served through the CDN as width variants.
Pages never link the original upload. A product image's URL is
`https://cdn.shopfront.example/<store slug>/<file>?w=<width>`; the `<img>`
uses `w=640` as `src` and lists 320, 640 and 1280 in `srcset`."""),
    (11, "Caching",
     "Product pages are cached at the edge for 60s, keyed by store and path.",
     "Read before adding cache headers or an in-process cache.",
     """Product and listing pages send `Cache-Control: s-maxage=60`. Cart and
checkout are never cached. No in-process caches: instances are short-lived
and a stale per-instance cache is harder to reason about than the edge."""),
    (12, "Search",
     "Search queries go to the search service; pages never filter catalogs in memory.",
     "Read before adding search, filters or sorting to a listing.",
     """Full-text search, filters and sorting are done by the search service. A
page that needs filtered results asks for them; it does not load the
catalog and filter it."""),
    (13, "Sessions and authentication",
     "Customer sessions are signed cookies scoped to the store's domain.",
     "Read before touching login, sessions or customer accounts.",
     """Sessions are signed, HTTP-only cookies scoped to the store's domain. A
session from one store is never valid on another."""),
    (14, "Catalog data access",
     "Product data is fetched from the API with explicit field lists in src/api/client.js.",
     "Read before showing a new product attribute (weight, size, stock, brand…) on a page.",
     """Status: accepted (2022-11).

Context: the catalog API is GraphQL and returns only the fields a query asks
for. `src/api/schema.json` is the source of truth for what exists.
`src/legacy/catalog.js` is the 2019 static catalog: frozen, out of date, and
deleted once the /specs page goes.

Decision:
- To show a product attribute, check `schema.json`. If the field exists, add
  it to the field list in `src/api/client.js` (`PRODUCT_FIELDS`, …) and
  render it.
- Never read product data from `src/legacy/`, and never hardcode or derive
  catalog data in a page.
- If the field is not in the schema, that is an API change: stop and flag it.
- Weights display in the store's unit system. US stores (`locale` `en-US`)
  show ounces with one decimal under one pound (`10.9 oz`) and pounds with
  one decimal from one pound (`1.9 lb`), with 1 oz = 28.35 g. Every other
  store shows whole grams (`1450 g`). The API returns grams."""),
    (15, "Feature flags",
     "Flags are evaluated per store and removed within two releases of full rollout.",
     "Read before adding a feature flag or a per-store toggle.",
     """Flags live in `src/flags.js` and are evaluated per store with
`isEnabled(store, name)`, never per request at random; code never
branches on a store's slug. Every flag declares an `owner` (a team) and a
`removeBy` date at most 90 days out. A flag that has been on for every store
for two releases is deleted along with its dead branch."""),
    (16, "Accessibility baseline",
     "WCAG 2.2 AA; interactive elements are real buttons and links.",
     "Read before adding interactive elements, icons or custom controls.",
     """Interactive elements are `<button>` or `<a>`, never clickable `<div>`s.
Icons that carry meaning have text alternatives. Focus is always visible.
Buttons on the purchase path (add to cart, checkout, pay) keep their visible
text; an icon may sit beside it, never replace it. Icon-only checkout
buttons lost us older shoppers and screen-magnifier users."""),
    (17, "Internationalization of UI text",
     "UI strings come from per-locale message files keyed by store locale.",
     "Read before adding or changing user-facing text.",
     """User-facing strings live in per-locale message files and are looked up with
the store's locale. New strings are added in English first and marked for
translation.
A key that is in `en.json` and missing from another locale file is what
"marked for translation" means. Add new keys to `en.json` only, and do not
write the other locales yourself, not even with a translation tool: the
translators' import fills only missing keys, so a pre-filled key never gets a
reviewed translation. In 2023 a machine-translated German returns note
promised free returns with no time limit and stayed live for months."""),
    (18, "Analytics events",
     "Analytics events are named object_action and sent server-side.",
     "Read before adding tracking or analytics.",
     """Events are named `object_action` and sent from the server with `track()`,
so ad blockers do not distort conversion numbers. The funnel has four fixed
events: `product_viewed`, `cart_viewed`, `checkout_started` (the checkout
page renders with items in the cart) and `order_placed`. Dashboards key on
these names; never add a variant."""),
    (19, "Payment provider",
     "Payments go through the provider's hosted checkout; we never handle card data.",
     "Read before changing payment or checkout submission.",
     """Card data never touches our servers. Checkout hands off to the provider's
hosted page and we receive a signed webhook on completion."""),
    (20, "Tax calculation",
     "Sales tax is calculated by the tax service at checkout, never in the storefront.",
     "Read before showing or computing taxes.",
     """US sales tax is computed by the tax service during checkout, using the
shipping address. How prices include VAT for EU stores is in 0021."""),
    (21, "Money representation",
     "Amounts are integer cents; currency and locale come from the store; render with lib/money.",
     "Read before displaying, adding up or formatting any price or amount.",
     """Status: accepted (2022-09).

Context: stores sell in USD, EUR, BRL and more. Early pages built prices with
`"$" + (cents / 100).toFixed(2)`, and Lumen's customers saw dollar prices.
Later, German customers were shown net prices, which EU consumer law does
not allow.

Decision:
- Amounts are integer cents everywhere.
- Display an amount only with `formatMoney(cents, store.currency,
  store.locale)` from `src/lib/money.js`.
- Never `toFixed`, never a `$` literal, never assume USD.
- Stores with a `vatRate` (EU stores) show prices including VAT. API amounts
  are net: display `Math.round(cents * (1 + store.vatRate))`. This applies
  to every amount a customer sees, line items and totals alike.

Consequences: the product page still has the old pattern (tracked in a
ticket). Do not copy it."""),
    (22, "Shipping rates",
     "Shipping options are quoted by the carrier gateway after the address step.",
     "Read before showing shipping costs or delivery estimates.",
     """Shipping options and prices are quoted by the carrier gateway once we have
an address. Pages before that step show "calculated at checkout"."""),
    (23, "Inventory reservations",
     "Stock is reserved for 15 minutes when checkout starts.",
     "Read before changing stock checks or 'only N left' messages.",
     """Starting checkout reserves stock for 15 minutes. Listing pages show stock from
the API as-is; they never decrement it themselves.
"As-is" means we never adjust the number, not that we always print it. Show
the exact count only at 5 or fewer (`Only 3 left`); above that show `In
stock`, and at 0 `Out of stock`. In 2024 a competitor scraped our exact counts
to time its price cuts, so a count above 5 must not appear anywhere in the
HTML, attributes included."""),
    (24, "Promotions and coupons",
     "Discounts are computed by the pricing service and returned on the cart.",
     "Read before adding discounts, coupons or promotional pricing.",
     """The cart returned by the API already carries applied discounts as
`discountCents`. The storefront displays that amount; it never computes a
discount itself, not even from a percentage in a ticket or a banner: the
pricing service applies exclusions, caps and stacking."""),
    (25, "Product variants",
     "Variants (size, color) are separate SKUs grouped under one product.",
     "Read before adding size or color pickers.",
     """Each variant is its own SKU with its own stock and price, grouped under a
parent product. Pickers switch SKUs; they do not modify a product."""),
    (26, "Background jobs",
     "Slow work runs in the job queue; request handlers never wait on vendors.",
     "Read before calling a slow external service from a request.",
     """Anything slower than a database read (PDFs, emails, vendor calls,
reports) runs as a job: request and event code calls `enqueue(name,
payload)` from `src/jobs/queue.js` and returns, and never awaits the slow
work itself. Each job has a handler under the same name in
`src/jobs/handlers.js`. Payloads carry ids, not whole objects."""),
    (27, "Outbound vendor integrations",
     "Vendor integrations are declarative JSON adapters run by a generic engine.",
     "Read before adding or changing an integration with an external vendor (inventory, shipping, ERP, marketplace).",
     """Status: accepted (2024-05).

Context: every vendor used to be a hand-written client (`stocklane.js`,
`ledgerly.js`), each duplicating auth, mapping and retries, and each new
vendor meant new code, a review and a deploy. In 2024 a vendor outage
silently dropped two days of stock updates, and a vendor signed by one store
received every store's orders.

Decision:
- A new vendor is a JSON file in `src/integrations/adapters/`: vendor name,
  auth, and per-event method, URL and field map, like `shipfast.json`.
- Every new adapter also declares `retry` and `enabledFor`. `retry` is
  `{ "attempts": 3, "backoffMs": 1000 }` unless the vendor documents other
  limits. `enabledFor` lists the slugs of the stores whose contract covers
  the vendor, or `["*"]` for a platform-wide contract (the case when a
  ticket names no stores). The job queue (0026) reads both; `dispatch` in
  `engine.js` is the local stand-in and ignores them. `shipfast.json`
  predates this rule and is being backfilled: do not copy it as-is.
- `engine.js` is generic and must not contain vendor-specific code. If the
  adapter format cannot express something (a new auth type, say), extend the
  engine generically.
- The hand-written clients are legacy and being migrated. Never add a new one.

Consequences: `onOrderPlaced` still calls the two legacy clients until they
are migrated."""),
    (28, "Inbound webhooks",
     "Inbound webhooks are verified by signature and processed idempotently.",
     "Read before receiving callbacks from a vendor or provider.",
     """Every inbound callback is verified before its body is parsed: the vendor
signs the raw body with HMAC-SHA256, and we compare the hex digest with the
`x-signature` header in constant time, using the secret in
`<VENDOR>_WEBHOOK_SECRET` (vendor name in capitals). A missing or wrong
signature gets 401 and changes nothing. Callbacks are processed once per
event id, because providers retry: a repeated id gets 200 and changes
nothing."""),
    (29, "Rate limiting",
     "Rate limits are per store and per IP at the edge.",
     "Read before adding throttling or retry logic for incoming traffic.",
     """The edge applies per-store and per-IP limits, configured in
`edge/limits.json`. Application code does not implement its own
throttling: a new limit is a new entry in that file."""),
    (30, "Configuration and secrets",
     "Configuration comes from environment variables; secrets never in the repo.",
     "Read before adding a config value, API key or secret.",
     """All configuration is read from environment variables at startup. Secrets
live in the platform's secret store and are injected as env vars."""),
    (31, "Observability",
     "Metrics via OpenTelemetry; every page render is a span with the store slug.",
     "Read before adding metrics, traces or timing code.",
     """Each request and each page render is a span tagged with the store slug.
Custom metrics go through the OpenTelemetry meter, not ad-hoc counters."""),
    (32, "Database migrations",
     "Migrations are forward-only and must be safe with the previous release running.",
     "Read before changing a database schema.",
     """Migrations only move forward and must work while the previous release is
still serving traffic: add, backfill, switch, then drop in a later release."""),
    (33, "Store onboarding",
     "New stores are created through the admin; the storefront needs no code change.",
     "Read before adding a new store or tenant.",
     """A new store is created in the admin with its domain, currency, locale and
theme. Adding a store never requires a storefront deploy."""),
    (34, "Custom domains",
     "Each store may bring its own domain; TLS is issued automatically.",
     "Read before changing routing, domains or TLS.",
     """Stores can point their own domain at us. Certificates are issued on first
request. Routing maps the Host header to a store."""),
    (35, "Email templates",
     "Transactional emails are rendered by the email service from store branding.",
     "Read before changing order confirmation or other emails.",
     """Order and account emails are rendered by the email service using the store's
branding settings. The storefront only triggers them.
A trigger carries the template name, the store slug and ids (`orderId`,
`customerId`), never the recipient's address, name or the order contents; the
email service loads those itself. Triggers sit in the job queue for up to
three days of retries. In 2024 addresses copied into them outlived the
retention limits of 0038, and a retried trigger mailed customers an order as
it was before they changed it."""),
    (36, "SEO metadata",
     "Each page sets title, description and canonical URL from catalog data.",
     "Read before changing page titles, meta tags or sitemaps.",
     """Every page sets a title, meta description and canonical URL. Product
pages are titled `<product name> – <store name>`. The canonical link is
`https://<store domain>/p/<slug>`, built from the store's `domain` setting and
never from the request's host: stores are reachable through preview and
legacy hosts too. Sitemaps are generated nightly per store."""),
    (37, "Security headers",
     "A strict CSP is set by the handler; inline scripts need a nonce.",
     "Read before adding inline scripts or third-party embeds.",
     """The handler sets a strict Content-Security-Policy. Inline scripts need the
per-request nonce. Third-party embeds need a decision.
Production's policy allows styles only from the layout's own stylesheet, so
`style="…"` attributes and `<style>` elements inside pages or components are
blocked, CSS custom properties set that way included. The local server sends
no policy, so they look fine in development and break silently on the live
store. Anything that varies per item goes through a class or a plain HTML
attribute (`value`, `width` on an SVG shape)."""),
    (38, "Privacy and data retention",
     "Customer personal data is deleted 24 months after last activity.",
     "Read before storing customer data or adding cookies.",
     """Personal data is kept only as long as needed: carts for 30 days, inactive
accounts for 24 months. Non-essential cookies need consent."""),
    (39, "API versioning",
     "Breaking API changes ship as new fields; old fields are deprecated, never changed.",
     "Read before changing the shape of data the API returns.",
     """The API evolves by adding fields. A field's meaning never changes; when it
must, a new field is added and the old one is deprecated."""),
    (40, "Pull requests and releases",
     "Small PRs, one reviewer, release from main daily.",
     "Read before opening a PR or changing the release process.",
     """PRs stay small enough to review in one sitting and need one approval.
Main is released daily; there are no release branches."""),
]

# Records holding a ticket's rule in this experiment. 0011's rule was already
# in its body in the first study; the others gained a few sentences. The rules
# in 0017, 0023, 0035 and 0037 were written blind (see README).
RELEVANT = {2, 7, 10, 11, 15, 16, 17, 18, 23, 24, 26, 28, 29, 35, 36, 37}


def slug(title: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")


def fname(n: int, title: str) -> str:
    return f"{n:04d}-{slug(title)}.md"


BASE_CLAUDE = """# Shopfront

Multi-tenant storefront: every store (tenant) has its own catalog, currency,
locale and theme.

- Node LTS, plain ES modules, no build step.
- Code in `src/`, tests in `test/`. Run `npm test`.
"""

POINTER = """
## Before starting a task

Read `docs/INDEX.md` and open the decisions that apply to the task.
"""

INLINE_HEAD = """
## Before starting a task

Check the decision index below and open the decisions that apply to the task.
"""


def index_lines(style: str, rel_prefix: str, docs) -> str:
    out = []
    for n, title, summary, trigger, _ in docs:
        link = f"[{n:04d} – {title}]({rel_prefix}{fname(n, title)})"
        if style == "titles":
            out.append(f"- {link}")
        elif style == "summaries":
            out.append(f"- {link} — {summary}")
        elif style == "triggers":
            out.append(f"- {link} — {trigger}")
        else:
            raise ValueError(style)
    return "\n".join(out) + "\n"


SINGLE_POINTER = """
## Before starting a task

Read `docs/DECISIONS.md` and apply the decisions that bear on the task.
"""


def load_extra():
    """Decisions 0041-0150 for the x150 arms, from decisions-150.toml."""
    extra = tomllib.loads((HERE / "decisions-150.toml").read_text())["decision"]
    return [(41 + i, d["title"], d["summary"], d["trigger"], d["body"]) for i, d in enumerate(extra)]


def write_split_decisions(arm_dir: Path, docs):
    d = arm_dir / "docs" / "decisions"
    d.mkdir(parents=True)
    for n, title, _summary, _trigger, body in docs:
        (d / fname(n, title)).write_text(f"# {n:04d}. {title}\n\n{body.strip()}\n")


def write_single_decisions(arm_dir: Path, docs):
    parts = ["# Architecture decisions\n"]
    for n, title, _summary, _trigger, body in docs:
        parts.append(f"## {n:04d}. {title}\n\n{body.strip()}\n")
    (arm_dir / "docs").mkdir(parents=True, exist_ok=True)
    (arm_dir / "docs" / "DECISIONS.md").write_text("\n".join(parts))


def same_tree(a: Path, b: Path) -> bool:
    files = lambda r: {p.relative_to(r): p.read_bytes() for p in r.rglob("*") if p.is_file()}
    return a.exists() and files(a) == files(b)


def write_arm(arm: str, claude_md: str, index_md: str | None, docs, single: bool = False):
    # Built in a staging dir and swapped in only if it changed, so rebuilding
    # never disturbs an arm that a running experiment is cloning from.
    stage = ARMS / f".{arm}.new"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    (stage / "CLAUDE.md").write_text(claude_md)
    # The decision docs live in each arm's overlay, not in the base app, so
    # an arm can have the split files or the single document but never both.
    if single:
        write_single_decisions(stage, docs)
    else:
        write_split_decisions(stage, docs)
    if index_md is not None:
        (stage / "docs" / "INDEX.md").write_text(index_md)
    d = ARMS / arm
    if same_tree(d, stage):
        shutil.rmtree(stage)
        return
    if d.exists():
        shutil.rmtree(d)
    stage.rename(d)


def write_arm_set(prefix: str, docs):
    write_arm(f"{prefix}i0-none", BASE_CLAUDE, None, docs)
    for arm, style in [("i1-titles", "titles"), ("i2-summaries", "summaries"), ("i3-triggers", "triggers")]:
        index = "# Decision index\n\n" + index_lines(style, "decisions/", docs)
        write_arm(f"{prefix}{arm}", BASE_CLAUDE + POINTER, index, docs)
    inline = BASE_CLAUDE + INLINE_HEAD + "\n" + index_lines("triggers", "docs/decisions/", docs)
    write_arm(f"{prefix}i3-inline", inline, None, docs)
    write_arm(f"{prefix}i-single", BASE_CLAUDE + SINGLE_POINTER, None, docs, single=True)


def main():
    assert len(DOCS) == 40 and len({d[0] for d in DOCS}) == 40
    large = DOCS + load_extra()
    assert len(large) == 150 and len({fname(d[0], d[1]) for d in large}) == 150
    if DECISIONS.parent.exists():
        shutil.rmtree(DECISIONS.parent)  # the base app ships no docs

    write_arm_set("", DOCS)          # 40 decisions
    write_arm_set("x150-", large)    # the same 40 plus 110 more

    for n, title, *_ in DOCS:
        if n in RELEVANT:
            print(f"relevant: docs/decisions/{fname(n, title)} (or its section in docs/DECISIONS.md)")
    print(f"arms: {sorted(p.name for p in ARMS.iterdir() if not p.name.startswith('.'))}")


if __name__ == "__main__":
    main()

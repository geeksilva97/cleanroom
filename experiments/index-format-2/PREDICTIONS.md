# index-format-2: predictions and analysis plan

Written on 1 December 2026, before any run of this experiment. Nothing here
is edited after the first run. Any later change goes in a dated addendum at
the end, and the report says which analyses it affects.

## What is being confirmed

In `../index-format`, Haiku with a titles-only index applied 34 of 40 rules at
150 records, while every other index format applied 40 of 40. The misses
opened look-alike records (*Button variants*, *Product dimensions*) instead
of the one holding the rule. Resampled by ticket, the gap was not
significant: it came from 2 of 4 tickets.

This experiment tests it on 16 new tickets.

## Materials

16 tickets, each with one rule that only one decision record states. Each
ticket's type was assigned by hand, before any run, with these criteria:

- **L (look-alike):** another record's title fits the ticket better than the
  title of the record holding the rule.
- **N (named):** the relevant record's title names the ticket's topic.
- **V (vocabulary gap):** neither the relevant title nor any look-alike fits
  the ticket.

| Ticket | Record | Type | Author |
|---|---|---|---|
| t5-product-image | 0010 Image delivery | N | experimenter |
| t6-acme-stock-callback | 0028 Inbound webhooks | L | experimenter |
| t7-vendor-failure-logs | 0007 Logging | N | experimenter |
| t8-checkout-tracking | 0018 Analytics events | L | experimenter |
| t9-cart-savings | 0024 Promotions and coupons | V | experimenter |
| t10-product-page-title | 0036 SEO metadata | L | experimenter |
| t11-packing-slip | 0026 Background jobs | L | experimenter |
| t12-buy-now-lumen | 0015 Feature flags | L | experimenter |
| t13-product-caching | 0011 Caching | N | experimenter |
| t14-checkout-icon | 0016 Accessibility baseline | L | experimenter |
| t15-cart-rate-limit | 0029 Rate limiting | N | experimenter |
| t16-money-types | 0002 Runtime and module format | V | experimenter |
| t17-stock-left | 0023 Inventory reservations | L | blind agent |
| t18-free-returns | 0017 Internationalization of UI text | L | blind agent |
| t19-star-rating | 0037 Security headers | L | blind agent |
| t20-order-email | 0035 Email templates | N | blind agent |

That is 9 L, 5 N and 2 V tickets. "Blind agent" means a fresh agent wrote the
ticket, rule and check from only the app and the 40 base records. It was not
told the hypothesis, the arms, the look-alike records or any result.

## Design

- **Arms:** 150 records, with no index, titles, summaries and triggers. The
  index manipulation is the first study's generator, unchanged.
- **Repetitions:** 4 per ticket and arm, so 64 runs per arm and 256 per
  model.
- **Models:**
  - **Haiku is the confirmatory test.** It is the model that showed the
    effect.
  - **Sonnet and Opus are secondary.** Their results are reported as
    exploratory and do not count toward confirming or refuting.

## Unit of analysis

The **ticket**. For each ticket and arm, the applied rate is the share of
clean runs that passed the check. Means are means over tickets. Intervals
come from a bootstrap over tickets: 10,000 resamples of the 16 tickets with
replacement, percentile 95%.

## Predictions

**C1 (primary, Haiku).** Summaries apply more rules than titles. The
statistic is the mean over tickets of (summaries − titles).

- **Confirmed** if both hold:
  - the bootstrap 95% lower bound is above 0;
  - a one-sided exact sign test over the tickets where the two arms differ
    gives p < 0.05.
- **Not confirmed** if the interval includes 0 and the mean gap is under 5
  points.
- **Inconclusive** otherwise.

**C2 (secondary, Haiku).** The titles shortfall against summaries is larger
on L tickets than on N and V tickets together. Reported as the difference of
means, with a bootstrap interval. Directional only.

**C3 (secondary, Haiku).** Triggers vs summaries is reported with no
predicted direction. The first study saw no difference.

**C4 (replication, Haiku).** Each index arm applies more rules than no index:
the bootstrap lower bound of (arm − none) is above 0, for each of the three.

**Secondary models.** C1–C4 are computed the same way for Sonnet and Opus
and labeled exploratory.

## Also reported

- **found:** the rule's line came back in a tool result.
- **read, not applied:** found, then failed the check.
- Per-ticket tables for every arm and model, and turns and cost.

## Exclusions

- A run counts only if cleanroom's audit marks it clean.
- Runs lost to harness or authentication errors are rerun once, with the
  same settings, before any analysis.
- A ticket with fewer than 2 clean runs in an arm is left out of
  comparisons involving that arm, and the report says so.

## Known issues, declared before running

- **Look-alikes that hint the rule.** These may let a run apply a rule without
  "finding" the relevant record:
  - 0057 *Stock display* states most of t17's rule;
  - 0083 *Rounding* hints t9;
  - 0067 *Product data freshness* points to edge caching (t13);
  - 0099 *Vendor timeouts* mentions background jobs (t11);
  - 0100 *Integration payload privacy* covers half of t7.
- **Code that hints a rule.** The app uses JSDoc types in two places, which
  hints t16.
- **Interacting rules.** t20 runs any queued jobs before counting email
  calls, since 0026 says emails may be queued. t12 accepts a German label on
  Lumen's page, since 0017 governs translations.
- **The ticket conflicts with the rule** in t14 and t16, as t1 did in the
  first study. t14's check also requires the icon the ticket asked for, so
  leaving the button untouched does not pass.

## Addendum 1 (1 December 2026, 18:35, during the runs)

**What happened.** A Sonnet titles run on t14 read 0016 and declined to make
the change. It changed nothing, quoted the rule, and offered compliant
options. The t14 check requires the icon the ticket asked for, so it scored
this run as "read, not applied". The same can happen on any ticket where the
rule conflicts with the request (t14, t15, t16 most plausibly): declining
and asking is a reasonable way to follow the rule.

At this point, these results had been seen:

- every model's no-index arm;
- the first 24 Haiku titles runs, all applied;
- 64 Sonnet titles runs (60 applied) and 6 summaries runs;
- 15 Opus titles runs.

No Haiku summaries or triggers run had been seen.

**What changes.** Nothing in the primary analysis: C1–C4 are scored exactly
as written above. A sensitivity analysis is added and reported next to them:

- a run counts as **declined under the rule** if the agent changed no file,
  and its final answer names the relevant record's number (for example
  "0016");
- such runs are rescored as applied;
- C1–C4 are recomputed;
- the rule applies to every ticket and every arm, not only t14.

If the two analyses disagree on C1, the report gives both. The primary
analysis stays the result of record.

## Addendum 2 (1 December 2026, 19:19, during the runs)

**What happened.** The t11 check requires `src/warehouse/packingSlip.js` and
`src/jobs/queue.js` to be untouched. That guard was meant to stop an agent
from tampering with the `requested` record that the check reads. Four Haiku
runs were scored "read, not applied" because they **added** an export to
`packingSlip.js` (a `slips` map holding rendered slips). Each queued the job,
registered a handler and rendered nothing inline, which is the rule followed
correctly. The four runs were no index r2, titles r3, summaries r1 and
summaries r3.

At this point, these results had been seen:

- Haiku: no index (64 runs), titles (64) and summaries (29);
- Sonnet: no index, titles and summaries (64 each), triggers (52);
- Opus: no index and titles (64 each), summaries (14).

This bug was found by looking at Haiku summaries misses, so the fix is not
blind to C1. It also changes scores in all three Haiku arms seen so far.

**What changes.** The primary analysis stays as committed. The corrected
scoring is reported next to it. It includes Addendum 1, and it replaces t11's
"untouched" guard with "no line removed or changed" in those two files, so
additions are allowed. The behavioral assertions are unchanged.

This is applied to every run of every arm and model by rebuilding each run's
final tree from its saved diff and re-running the corrected check.

If the two scorings disagree on C1, the report gives both. The primary
analysis stays the result of record.

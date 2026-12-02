# index-format-2

A confirmation study for `../index-format`. In that study, a titles-only
decision index lost rules to look-alike records at 150 decisions with Haiku,
but the effect came from only 2 tickets. This experiment tests it on **16 new
tickets × 4 reps** instead of 4 tickets × 10.

- **Predictions and analysis plan:** `PREDICTIONS.md`. They were written
  before any run.
- **Tickets:** `TICKETS.md`. 12 were written by the experimenter and 4 by an
  agent that was not told the hypothesis.

## What changed from the first study

- **The same generator, records and index formats.** The 110 look-alike
  records in `decisions-150.toml` are unchanged. Titles, summaries and
  triggers are unchanged for every record.
- **16 base records each gained one rule,** written as a few sentences in the
  record's existing paragraph. They stay short, like the other records. In
  the first study the four relevant records were longer and more structured,
  which was a threat to validity.
- **The app gained what the tickets need:**
  - a pure request handler (`handle()` in `src/server.js`) the checks can
    call without a network;
  - a job queue, feature flags, server-side analytics, an inventory store, an
    order store and a packing-slip renderer;
  - locale message files, an email trigger, `edge/limits.json`;
  - store domains, cart discounts, ratings and one out-of-stock product.
  The tests cover the new modules but none of the rules.
- **Only four arms run, all at 150 decisions:** no index, titles, summaries
  and triggers.

## Run

```
python3 -I build.py               # generate the arm overlays (not committed)
python3 -I checks/selftest.py     # prove the checks (61 cases, with the corrected t11 check)
export CLAUDE_CODE_OAUTH_TOKEN=…  # from `claude setup-token`
cleanroom run                                      # Haiku: 4 arms × 16 tickets × 4 reps = 256 runs
cleanroom run --config experiment.sonnet.toml      # secondary
cleanroom run --config experiment.opus.toml        # secondary
cleanroom report --out results.md
```

Cost per model, estimated from the first study's per-run costs at 150
decisions, and actual:

| Model | Estimated | Actual |
|---|---|---|
| Haiku | about $2 | $2.50 |
| Sonnet | about $15 | $19.22 |
| Opus | about $40 | $53.77 |

## Analysis

```
python3 analysis/analyze.py haiku sonnet opus   # C1–C4 as committed in PREDICTIONS.md
python3 analysis/rescore.py <model>             # corrected scoring (addenda 1 and 2)
python3 analysis/data.py                        # per-ticket counts
```

The corrected scoring rebuilds each run's final tree from its saved diff, on
top of the arm's overlay, and reruns `checks/corrected/t11-packing-slip.mjs`.
On the original t11 check, the rebuilt trees reproduce the harness's result in
48 of 48 runs.

## Result

Run on 1 December 2026, 17:39–23:06 (UTC−3). 767 of 768 runs were clean.

| Model | No index | Titles | Summaries | Triggers |
|---|---|---|---|---|
| Haiku | 53/64 | 60/64 | 59/64 | 63/63 |
| Sonnet | 36/64 | 60/64 | 59/64 | 63/64 |
| Opus | 60/64 | 64/64 | 61/64 | 61/64 |

These are the committed scores. The primary test failed. For Haiku,
summaries minus titles was −1.6 points (95% CI −6.2 to +3.1, sign test
p = 0.88), so the titles result from the first study is **not confirmed**.
The corrected scoring gives the same answer, and so does leaving out t14,
whose check mostly failed agents that followed its rule.

- **Look-alikes caused misses in any format whose index line did not describe
  the rule.** In t19, both titles and summaries lost runs to 0056 *Product
  reviews*.
- **No-index results depended on who wrote the ticket.** Rules were applied in
  87% of no-index runs on the experimenter's 12 tickets and 50% on the 4
  blind-written ones.

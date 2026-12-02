# Pre-registered analysis for index-format-2 (PREDICTIONS.md, commit 82a136d).
# Reads each run's audit from $TMPDIR/cleanroom/index-format-2-<model>/runs.
#
#   python3 analysis/analyze.py haiku sonnet opus          # committed scoring
#   python3 -c "import json, sys; sys.path.insert(0, 'analysis'); import analyze; \
#     analyze.report('haiku', json.load(open('analysis/overrides-haiku.json')), 'corrected')"
import json, glob, os, sys, random, collections
from math import comb
TYPES = {"t5":"N","t6":"L","t7":"N","t8":"L","t9":"V","t10":"L","t11":"L","t12":"L","t13":"N","t14":"L","t15":"N","t16":"V","t17":"L","t18":"L","t19":"L","t20":"N"}
ARMS = ["i0-none","i1-titles","i2-summaries","i3-triggers"]
def load(model, override=None):
    R = os.path.expandvars(f"$TMPDIR/cleanroom/index-format-2-{model}/runs")
    cell = collections.defaultdict(list)
    for f in glob.glob(R + "/*.audit.json"):
        d = json.load(open(f))
        if not d["clean"]: continue
        k = (d["arm"].replace("x150-", ""), d["task"].split("-")[0])
        ok = bool(d["applied"])
        if override is not None:
            ok = override.get(os.path.basename(f)[:-11], ok)
        cell[k].append(ok)
    return cell
def rates(cell):
    return {k: sum(v)/len(v) for k, v in cell.items() if len(v) >= 2}
def boot(diffs, n=10000, seed=1):
    rnd = random.Random(seed); m = len(diffs); out = []
    for _ in range(n):
        s = [diffs[rnd.randrange(m)] for _ in range(m)]; out.append(sum(s)/m)
    out.sort(); return out[int(0.025*n)], out[int(0.975*n)-1]
def sign_one_sided(diffs):
    pos = sum(d > 0 for d in diffs); neg = sum(d < 0 for d in diffs); n = pos + neg
    if n == 0: return pos, neg, 1.0
    return pos, neg, sum(comb(n, k) for k in range(pos, n+1)) / 2**n
def contrast(r, a, b, tickets):
    ds = [r[(b, t)] - r[(a, t)] for t in tickets if (a, t) in r and (b, t) in r]
    mean = sum(ds)/len(ds); lo, hi = boot(ds)
    return ds, mean, lo, hi
def report(model, override=None, label="primary"):
    cell = load(model, override); r = rates(cell)
    T = sorted(TYPES, key=lambda x: int(x[1:]))
    print(f"\n### {model} ({label})")
    for a in ARMS:
        n = sum(len(cell[(a,t)]) for t in T); k = sum(sum(cell[(a,t)]) for t in T)
        print(f"  {a:13} {k}/{n}   " + " ".join(f"{t}:{sum(cell[(a,t)])}/{len(cell[(a,t)])}" for t in T if sum(cell[(a,t)]) < len(cell[(a,t)])))
    ds, mean, lo, hi = contrast(r, "i1-titles", "i2-summaries", T)
    pos, neg, p = sign_one_sided(ds)
    verdict = "confirmed" if lo > 0 and p < 0.05 else ("not confirmed" if lo <= 0 <= hi and mean*100 < 5 else "inconclusive")
    print(f"  C1 summaries-titles: mean {mean*100:+.1f} pts, 95% CI [{lo*100:+.1f}, {hi*100:+.1f}], sign test {pos}+/{neg}- p={p:.3f} -> {verdict}")
    L = [t for t in T if TYPES[t] == "L"]; NV = [t for t in T if TYPES[t] != "L"]
    dl = [r[("i2-summaries",t)] - r[("i1-titles",t)] for t in L]; dn = [r[("i2-summaries",t)] - r[("i1-titles",t)] for t in NV]
    rnd = random.Random(2); bs = []
    for _ in range(10000):
        a = [dl[rnd.randrange(len(dl))] for _ in dl]; b = [dn[rnd.randrange(len(dn))] for _ in dn]
        bs.append(sum(a)/len(a) - sum(b)/len(b))
    bs.sort()
    print(f"  C2 shortfall L minus N+V: {(sum(dl)/len(dl)-sum(dn)/len(dn))*100:+.1f} pts, 95% CI [{bs[250]*100:+.1f}, {bs[9749]*100:+.1f}]")
    _, m3, lo3, hi3 = contrast(r, "i2-summaries", "i3-triggers", T)
    print(f"  C3 triggers-summaries: {m3*100:+.1f} pts [{lo3*100:+.1f}, {hi3*100:+.1f}]")
    for a in ARMS[1:]:
        _, m4, lo4, hi4 = contrast(r, "i0-none", a, T)
        print(f"  C4 {a}-none: {m4*100:+.1f} pts [{lo4*100:+.1f}, {hi4*100:+.1f}] -> {'supported' if lo4 > 0 else 'not supported'}")
if __name__ == "__main__":
    for m in sys.argv[1:]: report(m)

# Per-ticket counts for the report: report-data.json, next to this script.
# Run rescore.py for every model first (it writes the overrides this reads).
import json, glob, os, statistics as st, collections
ARMS=["i0-none","i1-titles","i2-summaries","i3-triggers"]
T=[f"t{i}" for i in range(5,21)]
out={}
for m in ["haiku","sonnet","opus"]:
    R=os.path.expandvars(f"$TMPDIR/cleanroom/index-format-2-{m}/runs")
    over=json.load(open(os.path.join(os.path.dirname(__file__),f"overrides-{m}.json")))
    A=[(os.path.basename(f)[:-11],json.load(open(f))) for f in glob.glob(R+"/*.audit.json")]
    cell=collections.defaultdict(lambda:[0,0,0,0]); turns=collections.defaultdict(list); cost=0; excl=[]
    for b,d in A:
        cost+=d.get("cost_usd") or 0
        if not d["clean"]: excl.append(b); continue
        a=d["arm"].replace("x150-",""); t=d["task"].split("-")[0]
        c=cell[(a,t)]; c[0]+=1; c[1]+=bool(d["applied"]); c[2]+=bool(over.get(b,d["applied"])); c[3]+=bool(d["found"])
        turns[a].append(d["num_turns"])
    out[m]={"cost":round(cost,2),"runs":len(A),"excluded":excl,
            "cells":{a:{t:cell[(a,t)] for t in T} for a in ARMS},
            "turns":{a:st.median(v) for a,v in turns.items()}}
json.dump(out,open(os.path.join(os.path.dirname(__file__),"report-data.json"),"w"))
for m,v in out.items():
    print(m,v["runs"],"runs",v["cost"],"excluded",v["excluded"],"turns",v["turns"])
    for a in ARMS:
        c=v["cells"][a]; print("  ",a,"primary",sum(x[1] for x in c.values()),"/",sum(x[0] for x in c.values()),"corrected",sum(x[2] for x in c.values()),"found",sum(x[3] for x in c.values()))

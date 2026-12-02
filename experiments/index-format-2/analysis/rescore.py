# Corrected scoring (PREDICTIONS.md, addenda 1 and 2). Writes overrides-<model>.json
# next to this script: run id -> applied under the corrected scoring.
#
#   python3 analysis/rescore.py haiku     # needs the runs in $TMPDIR/cleanroom and built arms
import json, glob, os, sys, shutil, subprocess, tempfile, secrets
EXP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REL = {"t5":"0010","t6":"0028","t7":"0007","t8":"0018","t9":"0024","t10":"0036","t11":"0026","t12":"0015",
       "t13":"0011","t14":"0016","t15":"0029","t16":"0002","t17":"0023","t18":"0017","t19":"0037","t20":"0035"}
def git(root, *a, check=True):
    return subprocess.run(["git", *a], cwd=root, check=check, capture_output=True, text=True)
def rebuild_and_check(arm, diff, checks):
    with tempfile.TemporaryDirectory() as tmp:
        root = os.path.join(tmp, "shopfront")
        shutil.copytree(os.path.join(EXP, "shopfront"), root)
        shutil.copytree(os.path.join(EXP, "arms", arm), root, dirs_exist_ok=True)
        git(root, "init", "-q", "-b", "main"); git(root, "add", "-A")
        git(root, "-c", "user.email=t@e", "-c", "user.name=t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "base")
        if diff.strip():
            p = os.path.join(tmp, "d.diff"); open(p, "w").write(diff)
            r = git(root, "apply", "--whitespace=nowarn", p, check=False)
            if r.returncode: return {c: None for c in checks}
        git(root, "add", "-A")
        out = {}
        for c in checks:
            nonce = secrets.token_hex(16)
            env = {**os.environ, "CLEANROOM_GIT_DIR": os.path.join(root, ".git"), "CLEANROOM_EXPERIMENT": EXP, "CLEANROOM_CLONE": root}
            r = subprocess.run(["node", os.path.join(EXP, "checks", c)], cwd=root, input=nonce + "\n", capture_output=True, text=True, env=env, timeout=60)
            out[c] = r.returncode == 0 and nonce in r.stdout
        return out
model = sys.argv[1]
R = os.path.expandvars(f"$TMPDIR/cleanroom/index-format-2-{model}/runs")
over, declined, t11 = {}, [], {"same": 0, "differ": [], "flipped": [], "apply_failed": []}
for f in sorted(glob.glob(R + "/*.audit.json")):
    d = json.load(open(f))
    if not d["clean"]: continue
    base = os.path.basename(f)[:-11]; t = d["task"].split("-")[0]
    diff = open(f[:-11] + ".diff").read() if os.path.exists(f[:-11] + ".diff") else ""
    answer = open(f[:-11] + ".md").read() if os.path.exists(f[:-11] + ".md") else ""
    ok = bool(d["applied"])
    if not diff.strip() and REL[t] in answer and not ok:
        over[base] = True; declined.append(base); continue
    if t == "t11":
        res = rebuild_and_check(d["arm"], diff, ["t11-packing-slip.mjs", "corrected/t11-packing-slip.mjs"])
        orig, corr = res["t11-packing-slip.mjs"], res["corrected/t11-packing-slip.mjs"]
        if orig is None: t11["apply_failed"].append(base); continue
        if orig == ok: t11["same"] += 1
        else: t11["differ"].append(base)
        if corr != ok: t11["flipped"].append((base, ok, corr))
        over[base] = corr
json.dump(over, open(os.path.join(os.path.dirname(__file__), f"overrides-{model}.json"), "w"), indent=1)
print(model, "declined->applied:", declined)
print(model, "t11 rebuild reproduces original check:", t11["same"], "differ:", t11["differ"], "apply failed:", t11["apply_failed"])
print(model, "t11 corrected flips:", t11["flipped"])

# cleanroom

Contamination-free A/B testing of what an AI agent finds under controlled
context — with OS-level isolation and **verified memory isolation**.

You give it a codebase, a scan prompt, a set of "arms" (each a different context
the agent gets), and a ground-truth list. It runs each arm in a sandbox, proves
nothing leaked, scores the findings, and prints a coverage matrix.

Built to answer questions like *"does a threat model actually make an AI scan
better, and does the agent even read it?"* — but the core is generic.

## Why it exists

An AI scan is only a fair test if the agent can't cheat. If the codebase was
just analyzed in the same workspace, the answers may sit one directory away: in
the repo, in git history, in the agent's long-term memory, in a prior session.
cleanroom makes that physically impossible and then **checks** that it held.

## The isolation model

Every run of the agent gets four guarantees, and the fourth is checked:

1. **OS sandbox** (`sandbox-exec`). An `allow default` profile with a deny list
   for file reads: the source tree, `~/.claude` (memory, hooks, sessions,
   settings), every *other* arm's clone, and anything you add. The jail holds
   even if the agent tries.
2. **Git-less clones.** Each arm runs against a `git archive` export — source
   only, no history, no branches, no remote to probe. (Diff-based skills get a
   synthetic git with the app as one branch vs an empty baseline.)
3. **No memory.** The agent runs with a **clean `CLAUDE_CONFIG_DIR`** — none of
   your settings, hooks (such as a memory injector), or global `CLAUDE.md` —
   plus `--strict-mcp-config` against an empty MCP file, so no MCP server
   (memory servers included) ever loads.
4. **Post-run assertion.** Every transcript is audited: if any `SessionStart`
   hook fired (a memory/context injection) or any answer-key term reached the
   agent's context, the run is flagged `CONTAMINATED` and does not count.

## Install

```
cargo build --release
# binary at target/release/cleanroom
```

## Authenticate the isolated config dir (once)

Because the clean config dir carries none of your `~/.claude`, it starts
unauthenticated. Pick one:

- **OAuth (subscription):** `cleanroom login --config <experiment.toml>` — opens
  a fresh Claude; run `/login`, finish in the browser, `/exit`. Reused by every
  run after that.
- **API key (CI / automation):** `export ANTHROPIC_API_KEY=...` — inherited by
  every run, no login needed.

cleanroom never reads your keychain. One exception to "carries none of your
`~/.claude`": if your credentials live in a file (`~/.claude/.credentials.json`,
the default on Linux), it is copied into the clean config dir so runs can
authenticate. Nothing else from `~/.claude` is copied.

## Use

```
cleanroom init my-exp/            # scaffold experiment.toml
# edit it: source repo, prompt, arms, ground truth, leak terms
cleanroom clone                   # build the clean clones + jails
cleanroom jail <arm>              # inspect an arm's sandbox profile
cleanroom run                     # arms × reps, jailed, memory-free
cleanroom audit                   # re-check every run for leakage
cleanroom score                   # keyword pre-pass + LLM judge vs ground truth
cleanroom report                  # coverage matrix (threats × arms)
```

Run one arm or rep while iterating: `cleanroom run --arm cold --rep 1`.

## An experiment is one file

`experiment.toml` describes everything: the target repo and how to clone it, the
shared prompt, the audit leak-terms, the scoring ground truth, and the arms.
An **arm** sets the context the agent gets:

- `context = "none"` — cold, no context.
- `context = "prepend"` — a doc prepended to the prompt (guaranteed in-loop).
- `context = "on-disk"` — a doc dropped into the clone (tests whether the agent
  reads it).
- `prompt_override` + `git_diff = true` — a diff-based skill such as
  `/security-review`, with the whole app presented as one reviewable change.

Tool policy is per-arm: `tools = "deny"` blocks Bash/Task/etc. for a pure
read-only scan; `tools = "allow"` lets a skill use Bash/git — the OS jail still
contains it.

## Task experiments (the agent edits code)

Add `[[task]]` entries and every arm runs every task, each run in a **fresh
clone** with a baseline commit. A task has its own `prompt`, the
`found_paths` whose reading counts as "found", and a `check` command run in
the clone afterwards (exit 0 = the rule was applied). `[tracking]
index_paths` marks files that count as "read the index". An arm's `overlay`
directory is copied over the clone, which is how arms vary CLAUDE.md and
docs. `cleanroom report` then prints index / found / applied rates per task
and arm. See `experiments/index-format/`.

## Worked example

`experiments/index-format/` is a complete task experiment on a fictional
storefront: five arms that differ only in how a decision index is written,
four trap tickets, deterministic checks, and a self-test that proves the
checks. It is the reference for how to lay out an experiment.

Scan experiments (findings scored by an LLM judge against a ground truth)
have the same layout: `experiment.toml`, `prompt.txt`, `context/` and
`ground-truth.toml`. Keep studies built on private or client code outside
this repo; cleanroom runs an experiment from any directory with
`--config path/to/experiment.toml`.

## Generated artifacts

Everything cleanroom produces lives under `$TMPDIR/cleanroom/<name>/` — clones,
jails, run transcripts, scores, and the clean config dir — deliberately outside
your source tree so the jail can deny `~/projects` wholesale. Your experiment
dir only holds inputs (`experiment.toml`, prompt, context docs, ground truth).

## Caveats

Single-machine, macOS `sandbox-exec`. The judge is an LLM and should be
spot-checked. n is whatever `reps` you set — treat small runs as directional.

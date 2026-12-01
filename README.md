# cleanroom

A/B experiments on what a coding agent reads and does, with each run isolated
and checked for contamination.

You give it a codebase, a set of **arms** (each a different context the agent
gets) and either a ground truth or a set of tasks. It runs every arm in a
macOS sandbox with a clean Claude Code config, audits every transcript, and
reports the results over the runs that stayed clean.

It answers questions like:

- *Does a threat model make an AI security scan find more, and does the agent even read it?*
- *Does the way decision docs are indexed change whether the agent finds a rule, and whether it applies it?*

## Why it exists

An agent experiment is only fair if the agent cannot cheat or carry state
between runs. The answers are often close by: in the repo you just analyzed,
in git history, in the agent's long-term memory, in an earlier session's
transcript, in a hook that injects context, in a skill synced to your account.

cleanroom removes those paths where it can, then **checks** each run and
excludes the ones where something got through.

## What every run gets

1. **A fresh clone.** A `git archive` export (tracked files only, no history)
   or a copy with `.git`, `.claude`, `CLAUDE.local.md` and `.env*` stripped.
   It is rebuilt for every run, so no rep sees another rep's edits.

2. **A clean Claude Code.** A separate `CLAUDE_CONFIG_DIR` holds only the
   login and cleanroom's settings: hooks off (plugin hooks included), auto-memory
   off, no MCP servers (`--strict-mcp-config`), no skills or slash commands
   unless an arm asks for them. Before each run, transcripts, memory, todos,
   user-level CLAUDE.md, skills, agents and per-project history are wiped, and
   the run's session files are moved out to the results afterwards.

3. **An exact tool list.** `--tools` makes only the arm's listed built-in tools
   exist in the session (no Task, WebFetch, Skill... unless listed).

4. **A cleared environment.** Only PATH, a scratch HOME and TMPDIR, LANG and
   the credential variable reach the agent. No SSH agent socket, no other
   tokens, no Claude Code session or messaging sockets.

5. **A Seatbelt jail** (`sandbox-exec`), written fresh for every run:
   - reads **and writes** denied under your home, `/tmp`, the per-user temp
     folders, the work dir, the experiment directory and the source tree;
   - re-allowed: the arm's clone, the clean config dir, the run's scratch dir,
     the claude binary and the toolchains you name (read-only);
   - localhost unreachable (local servers, including memory servers);
   - `launchctl`, `open` and `osascript` cannot run, so work cannot be handed
     to a process outside the jail.

6. **A process group.** The agent and everything it starts are killed when the
   run ends, on timeout or not.

7. **An audit.** A run counts only if it finished with `subtype: success` and
   no error, did not time out, fired no hook (`--include-hook-events`), wrote no
   memory file, leaked no answer-key term (`leak_terms`), and the harness's own
   steps succeeded. Everything else is reported as excluded, never as a zero.

## Threat model and limits

cleanroom is built for an **honest-but-curious agent**: one that explores,
greps the filesystem, and would use anything it finds. Against that it holds,
and `cleanroom jail <arm>` shows exactly what is denied.

It is **not** a VM. Seatbelt with `allow default` still leaves:

- **The network.** The agent needs the API, so outbound traffic is open. It
  can fetch anything public, including your experiment if you publish it.
- **Mach services.** Not every IPC path out of the sandbox is closed.
- **Your keychain, if you authenticate through it** (see below).
- **`setsid` daemons.** They leave the process group; cleanroom also kills
  any process naming the run's directories, which catches most but not all.

For runs you do not trust at all, use a separate macOS user or a VM.

## Install

```
cargo build --release
# binary at target/release/cleanroom
```

Requires macOS (`sandbox-exec`) and Claude Code (`claude` on PATH).

## Authenticate

The clean config dir starts with no login. Pick one:

- **A token in the environment (recommended).** Export a dedicated token from
  `claude setup-token` as `CLAUDE_CODE_OAUTH_TOKEN`, or a spend-capped
  `ANTHROPIC_API_KEY`. It is passed to the agent and nothing else is: the
  keychain stays closed to the jail. The agent can read this token from its
  environment, so use one you can revoke.
- **Keychain login.** `cleanroom login --config <experiment.toml>` in a real
  terminal opens a fresh Claude; run `/login`, then `/exit`. Claude Code reads
  that login from the macOS keychain with the `security` tool, so the jail must
  let the agent do the same: **a jailed agent can then read Claude's keychain
  items, your main Claude token included.** cleanroom warns on every run in
  this mode. The login's access token also expires after some hours, and the
  jailed agent cannot save the refreshed one, so long experiments stop
  partway. Use a token from `claude setup-token` for anything longer than a
  pilot.

cleanroom stops an experiment on the first authentication error, and after
three runs in a row that errored before doing any work, whatever the cause.

If your organization manages Claude Code settings, they apply inside the jail
too (for example, telemetry endpoints).

## Use

```
cleanroom init my-exp/            # scaffold experiment.toml
cleanroom clone --arm <arm>       # build one arm's clone + jail, to inspect
cleanroom jail <arm>              # print an arm's sandbox profile
cleanroom run                     # arms × tasks × reps
cleanroom run --arm a --task t --rep 1   # one run while iterating
cleanroom audit                   # re-check transcripts for leaks and hooks
cleanroom score                   # scan experiments: jailed LLM judge
cleanroom report --out results.md
```

Commands read `experiment.toml` from the current directory; pass
`--config path/to/experiment.toml` to run one from anywhere. Keep experiments
built on private or client code outside this repo.

## The experiment file

`experiment.toml` describes the whole experiment. Unknown keys and values are
errors.

| Section | Keys |
|---|---|
| `[experiment]` | `name`, `model`, `reps`, `timeout_secs`, `max_budget_usd` (per run), `check_timeout_secs`, `work_dir`, `claude_config` (share one login between experiments; a lock keeps two runs from using it at once) |
| `[target]` | `source`, `method` = `git-archive` (default) or `copy` |
| `[isolation]` | `resolve` (commands that print a binary the agent needs, e.g. `node -p process.execPath`; its directory goes on PATH and its install becomes readable, even behind version-manager shims), `path`, `allow_read`, `deny`, `env` (extra variable names to pass through) |
| `[audit]` | `leak_terms` (strings that must never reach the agent), `allow_terms` |
| `[[arm]]` | `id`, `context` = `none` / `prepend` / `on-disk`, `context_file`, `context_dest`, `overlay` (a directory copied over the clone), `tools`, `slash_commands`, `has_index`, `prompt_override`, `git_diff`, `deny_extra` |

### Scan experiments

A `[prompt]`, a `[scoring]` ground truth, and arms that vary the context. The
agent's output is split into findings by `[findings] markers`. `cleanroom
score` sends each clean run's findings to a judge that runs jailed, with no
tools, from an empty directory; the findings are fenced as untrusted data, and
a "found" or "partial" verdict must quote text that really appears in them.
`cleanroom report` prints a threats × arms matrix over the scored runs.

An arm can replace the prompt with a slash command (`prompt_override =
"/security-review"`, `slash_commands = true`) and, with `git_diff = true`, see
the whole app as one reviewable branch.

### Task experiments

`[[task]]` entries turn the experiment into one where the agent edits code.
Every arm runs every task; arms need `Edit` or `Write` in `tools`.

- `found_text`: one-line strings from the doc that holds the rule. **found**
  means one of them came back in a tool result, whether the agent used Read,
  `cat`, `sed`, a glob or grep.
- `[tracking] index_text`: the same, for "read the index".
- `check`: a shell command run in the clone after the agent finishes.

The check runs **jailed with no network**, under a timeout, with
`CLEANROOM_CLONE`, `CLEANROOM_EXPERIMENT` and `CLEANROOM_GIT_DIR` set. The
baseline git dir lives outside the clone, so the agent can neither read nor
rewrite it, and the agent's changes (new and deleted files included) are
staged against it before the check runs.

**Check contract:** cleanroom writes a nonce line to the check's stdin. The
rule counts as applied only if the check exits 0 **and** prints that nonce.
Read the nonce before importing any agent-written code, and keep it private,
so code the agent wrote cannot fake a pass by printing or exiting early. See
`experiments/index-format/checks/lib.mjs`.

`cleanroom report` prints, per task and arm: index, found, applied, and
"read, not applied" (the agent saw the rule and still broke it).

## Worked example

`experiments/index-format/` is a complete task experiment on a fictional
storefront: six arms that differ only in how project decisions are indexed,
four trap tickets, behavioral checks, and `checks/selftest.py`, which proves
the checks against untouched, wrong and correct fixes (including agent code
that tries to fake a pass).

## Generated artifacts

Everything cleanroom writes lives under `$TMPDIR/cleanroom/<name>/` (or
`work_dir`): clones, baselines, jails, runs and scores. Per run, `runs/`
holds the transcript (`.jsonl`), the final answer (`.md`), the diff, the
archived session and `audit.json` with every check above. macOS clears
`$TMPDIR` after a few days of disuse; copy results you want to keep.

## Caveats

- macOS only (`sandbox-exec`).
- The scan judge is an LLM. Its quotes are verified, but spot-check verdicts.
- n is whatever `reps` you set. Treat small runs as directional.

## License

MIT. See [LICENSE](LICENSE).

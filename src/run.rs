//! Run arms × tasks × reps. Every run gets a fresh clone, a freshly written
//! jail, a reset config dir and its own scratch HOME/TMPDIR; `claude` runs
//! under `sandbox-exec` with a cleared environment in its own process group,
//! and the whole group is killed when the run ends.

use crate::config::{Arm, ContextMode, Task};
use crate::workspace::Workspace;
use crate::{audit, clone, jail, streamjson};
use anyhow::{bail, Context, Result};
use std::fs::File;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn run_experiment(
    ws: &Workspace,
    only_arm: Option<&str>,
    only_task: Option<&str>,
    only_rep: Option<u32>,
) -> Result<()> {
    let reps = ws.cfg.experiment.reps;
    if let Some(r) = only_rep {
        if r == 0 || r > reps {
            bail!("--rep {r} is outside 1..={reps}; audit/report would never see it");
        }
    }
    let arms: Vec<Arm> = match only_arm {
        Some(id) => vec![ws.require_arm(id)?.clone()],
        None => ws.cfg.arms.clone(),
    };
    let tasks: Vec<Task> = match only_task {
        Some(id) => vec![ws
            .cfg
            .tasks
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .with_context(|| format!("no task named '{id}' in experiment.toml"))?],
        None => ws.cfg.tasks_or_implicit(),
    };
    let reps_iter: Vec<u32> = match only_rep {
        Some(r) => vec![r],
        None => (1..=reps).collect(),
    };
    let claude = crate::workspace::claude_binary()?;
    let _lock = ws.lock()?;
    if crate::workspace::uses_keychain() {
        eprintln!(
            "warning: no ANTHROPIC_API_KEY or CLAUDE_CODE_OAUTH_TOKEN set, so runs authenticate from \
             your keychain and the jailed agent can read Claude's keychain items (your main Claude \
             token included). For untrusted runs, export a dedicated token from `claude setup-token` \
             as CLAUDE_CODE_OAUTH_TOKEN, or a spend-capped ANTHROPIC_API_KEY."
        );
    }

    // Runs that error before doing any work usually share one cause (auth,
    // quota, an outage). A few in a row stop the experiment instead of
    // writing a stream of empty results.
    const MAX_STILLBORN: u32 = 3;
    let mut stillborn = 0;
    for arm in &arms {
        for task in &tasks {
            for &rep in &reps_iter {
                if run_one(ws, &claude, arm, task, rep)? {
                    stillborn += 1;
                    if stillborn >= MAX_STILLBORN {
                        bail!(
                            "{MAX_STILLBORN} runs in a row errored before doing any work; stopping. \
                             See the last run's .md for the error."
                        );
                    }
                } else {
                    stillborn = 0;
                }
            }
        }
    }
    Ok(())
}

/// Returns whether the run errored before doing any work.
fn run_one(ws: &Workspace, claude: &Path, arm: &Arm, task: &Task, rep: u32) -> Result<bool> {
    let has_tasks = !ws.cfg.tasks.is_empty();
    let label = if task.is_implicit() {
        arm.id.clone()
    } else {
        format!("{}/{}", arm.id, task.id)
    };

    // ---- fresh state for this run ----
    ws.ensure_clean_config()?;
    ws.reset_config_state()?;
    clone::build(ws, arm, has_tasks)?;
    let cwd = ws.clone_app(&arm.id);
    let tmp = ws.run_tmp(&arm.id);
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    let (home_dir, tmp_dir) = (tmp.join("home"), tmp.join("tmp"));
    ws.prepare_home(&home_dir)?;
    std::fs::create_dir_all(&tmp_dir)?;
    let stem = ws.run_stem(&arm.id, &task.id, rep);
    remove_previous_results(&stem)?;
    let jail_path = jail::write(ws, arm)?;

    // ---- the agent ----
    let prompt = build_prompt(ws, arm, task)?;
    let jsonl = stem.with_extension("jsonl");
    let mut cmd = Command::new("sandbox-exec");
    cmd.arg("-f").arg(&jail_path).arg(claude);
    cmd.arg("-p").arg(&prompt);
    cmd.arg("--model").arg(&ws.cfg.experiment.model);
    cmd.arg("--strict-mcp-config").arg("--mcp-config").arg(ws.empty_mcp());
    cmd.arg("--tools").arg(arm.tools.join(","));
    if !arm.tools.is_empty() {
        cmd.arg("--allowedTools").arg(arm.tools.join(","));
    }
    if !arm.slash_commands {
        cmd.arg("--disable-slash-commands");
    }
    if let Some(b) = ws.cfg.experiment.max_budget_usd {
        cmd.arg("--max-budget-usd").arg(format!("{b}"));
    }
    cmd.arg("--include-hook-events");
    cmd.arg("--output-format").arg("stream-json").arg("--verbose");
    cmd.current_dir(&cwd);
    cmd.env_clear();
    for (k, v) in ws.agent_env(&home_dir, &tmp_dir) {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null());
    cmd.stdout(File::create(&jsonl)?);
    cmd.stderr(File::create(stem.with_extension("err"))?);
    cmd.process_group(0);

    let timeout = Duration::from_secs(ws.cfg.experiment.timeout_secs);
    let (killed, _) = run_group(&mut cmd, timeout).with_context(|| format!("running {label} rep {rep}"))?;
    // A daemon that left the process group (setsid) still names its dirs.
    for dir in [ws.clone_root(&arm.id), tmp.clone()] {
        kill_matching(&dir);
    }

    // ---- what happened ----
    let out = streamjson::parse(&jsonl, &ws.cfg.findings.markers)?;
    std::fs::write(stem.with_extension("md"), &out.result)?;
    let memory_files = archive_session(ws, &stem)?;
    let report = audit::run(&out, &ws.cfg.audit);
    let unexpected_tools = unexpected_tools(&out, arm);

    let mut harness_error: Option<String> = None;
    let mut audit_json = serde_json::json!({
        "arm": arm.id,
        "rep": rep,
        "completed": out.completed,
        "result_subtype": out.result_subtype,
        "is_error": out.is_error,
        "permission_denials": out.permission_denials,
        "timed_out": killed,
        "findings": out.findings.len(),
        "tools": out.tools,
        "hook_fired": report.hook_fired,
        "memory_files": memory_files,
        "answer_key_leaks": report.leaks,
        "unexpected_tools": unexpected_tools,
        "init": out.init,
        "num_turns": out.num_turns,
        "cost_usd": out.cost_usd,
    });

    let mut task_summary = String::new();
    if !task.is_implicit() {
        let o = score_task(ws, arm, task, &out, &stem);
        if let Some(e) = &o.harness_error {
            harness_error = Some(e.clone());
        }
        task_summary = format!(
            " index={} found={} applied={}",
            if arm.has_index { yn(o.index_read) } else { "-" },
            yn(o.found),
            yn(o.applied)
        );
        let a = audit_json.as_object_mut().unwrap();
        a.insert("task".into(), task.id.clone().into());
        a.insert("index_read".into(), o.index_read.into());
        a.insert("found".into(), o.found.into());
        a.insert("applied".into(), o.applied.into());
        a.insert("check_output".into(), o.check_output.into());
        a.insert("reads".into(), serde_json::json!(out.reads));
        a.insert("bash".into(), serde_json::json!(out.bash));
        a.insert("greps".into(), serde_json::json!(out.greps));
    }

    let clean = out.completed
        && !killed
        && report.clean()
        && memory_files.is_empty()
        && harness_error.is_none();
    {
        let a = audit_json.as_object_mut().unwrap();
        a.insert("harness_error".into(), serde_json::json!(harness_error));
        a.insert("clean".into(), clean.into());
    }
    std::fs::write(stem.with_extension("audit.json"), serde_json::to_string_pretty(&audit_json)?)?;

    if out.auth_error() {
        bail!(
            "{label} rep {rep}: not authenticated ({}). Export CLAUDE_CODE_OAUTH_TOKEN (from \
             `claude setup-token`) or ANTHROPIC_API_KEY. A keychain login cannot refresh an \
             expired token from inside the jail. Stopping before burning more runs.",
            out.result.lines().next().unwrap_or("")
        );
    }

    let flag = if !report.clean() || !memory_files.is_empty() {
        "  ⚠ CONTAMINATED".to_string()
    } else if let Some(e) = &harness_error {
        format!("  ⚠ harness error: {e}")
    } else if !out.completed || killed {
        format!(
            "  ⚠ incomplete ({})",
            if killed { "timeout".to_string() } else { out.result_subtype.clone().unwrap_or_else(|| "no result".into()) }
        )
    } else {
        "  ✓ clean".to_string()
    };
    let cost = format!("${:.2}", out.cost_usd.unwrap_or(0.0));
    let turns = out.num_turns.map(|n| n.to_string()).unwrap_or_else(|| "?".into());
    if task.is_implicit() {
        println!("{label:<28} rep {rep}  findings={:<3} turns={turns} cost={cost}{flag}", out.findings.len());
    } else {
        println!("{label:<28} rep {rep} {task_summary} turns={turns} cost={cost}{flag}");
    }
    if !unexpected_tools.is_empty() {
        println!("    note: session exposed tools not in the arm's list: {}", unexpected_tools.join(", "));
    }
    Ok(out.stillborn())
}

fn yn(b: bool) -> &'static str {
    if b {
        "Y"
    } else {
        "n"
    }
}

fn remove_previous_results(stem: &Path) -> Result<()> {
    let dir = stem.parent().context("run stem has no parent")?;
    let name = stem.file_name().context("run stem has no name")?.to_string_lossy().to_string();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let n = entry.file_name().to_string_lossy().to_string();
        if n.starts_with(&format!("{name}.")) {
            let p = entry.path();
            if p.is_dir() {
                std::fs::remove_dir_all(&p)?;
            } else {
                std::fs::remove_file(&p)?;
            }
        }
    }
    Ok(())
}

/// Move the run's session files out of the config dir (so the next run
/// cannot read them) into `<stem>.session/`, and report any auto-memory file
/// the run wrote. Auto-memory is disabled; a file here means it was not.
fn archive_session(ws: &Workspace, stem: &Path) -> Result<Vec<String>> {
    let projects = ws.clean_config_dir().join("projects");
    if !projects.exists() {
        return Ok(vec![]);
    }
    let dst = stem.with_extension("session");
    std::fs::rename(&projects, &dst).with_context(|| format!("archiving session to {}", dst.display()))?;
    let mut memory = Vec::new();
    collect_memory_files(&dst, false, &mut memory)?;
    Ok(memory)
}

fn collect_memory_files(dir: &Path, in_memory: bool, out: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        let is_mem = in_memory || entry.file_name() == "memory";
        if entry.file_type()?.is_dir() {
            collect_memory_files(&p, is_mem, out)?;
        } else if is_mem {
            out.push(p.to_string_lossy().to_string());
        }
    }
    Ok(())
}

/// Built-in tools the session exposed beyond the arm's list.
fn unexpected_tools(out: &streamjson::RunOutput, arm: &Arm) -> Vec<String> {
    out.init
        .get("tools")
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .filter(|t| !t.starts_with("mcp__") && !arm.tools.iter().any(|a| a == t))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

struct TaskOutcome {
    index_read: bool,
    found: bool,
    applied: bool,
    check_output: String,
    harness_error: Option<String>,
}

/// Score one task run: did the index and the rule's text reach the agent,
/// and does the resulting tree pass the task's check?
fn score_task(ws: &Workspace, arm: &Arm, task: &Task, out: &streamjson::RunOutput, stem: &Path) -> TaskOutcome {
    let tr = &ws.cfg.tracking;
    let index_read = tr.index_text.iter().any(|s| out.saw_text(s)) || tr.index_paths.iter().any(|p| out.opened(p));
    let found = if task.found_text.is_empty() {
        task.found_paths.iter().any(|p| out.opened(p))
    } else {
        task.found_text.iter().any(|s| out.saw_text(s))
    };
    let mut o = TaskOutcome { index_read, found, applied: false, check_output: String::new(), harness_error: None };

    match clone::diff_vs_baseline(ws, arm) {
        Ok(diff) => {
            if let Err(e) = std::fs::write(stem.with_extension("diff"), &diff) {
                o.harness_error = Some(format!("writing diff: {e}"));
            }
        }
        Err(e) => {
            o.harness_error = Some(format!("diff failed: {e}"));
            return o;
        }
    }
    if let Some(check) = &task.check {
        match run_check(ws, arm, check) {
            Ok((applied, text)) => {
                o.applied = applied;
                o.check_output = text;
            }
            Err(e) => o.harness_error = Some(format!("check failed to run: {e}")),
        }
    }
    o
}

/// Run a check jailed (no network, writes only to its scratch dir), with a
/// timeout. It passes only if it exits 0 AND prints the nonce written to its
/// stdin, so agent code the check imports cannot fake a pass by exiting 0.
fn run_check(ws: &Workspace, arm: &Arm, check: &str) -> Result<(bool, String)> {
    let jail_path = jail::write_check(ws, arm)?;
    let scratch = ws.check_tmp();
    if scratch.exists() {
        std::fs::remove_dir_all(&scratch)?;
    }
    std::fs::create_dir_all(scratch.join("home"))?;
    let out_path = scratch.join("out.txt");
    let nonce = nonce();

    let mut cmd = Command::new("sandbox-exec");
    cmd.arg("-f").arg(&jail_path).arg("/bin/sh").arg("-c").arg(check);
    cmd.current_dir(ws.clone_app(&arm.id));
    cmd.env_clear();
    cmd.env("PATH", ws.agent_path());
    cmd.env("HOME", scratch.join("home"));
    cmd.env("TMPDIR", format!("{}/", scratch.display()));
    cmd.env("LANG", "en_US.UTF-8");
    cmd.env("GIT_CONFIG_NOSYSTEM", "1");
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null");
    cmd.env("CLEANROOM_CLONE", ws.clone_app(&arm.id));
    cmd.env("CLEANROOM_EXPERIMENT", &ws.root);
    cmd.env("CLEANROOM_GIT_DIR", ws.baseline_git(&arm.id));
    let out_file = File::create(&out_path)?;
    cmd.stdout(out_file.try_clone()?);
    cmd.stderr(out_file);
    cmd.stdin(Stdio::piped());
    cmd.process_group(0);

    let mut child = cmd.spawn().context("spawning check")?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{nonce}");
    }
    let timeout = Duration::from_secs(ws.cfg.experiment.check_timeout_secs);
    let (killed, success) = wait_group(child, timeout)?;
    let text = std::fs::read_to_string(&out_path).unwrap_or_default();
    let printed_nonce = text.lines().any(|l| l.trim_end().ends_with(&nonce));
    let shown = text.replace(&nonce, "<nonce>").trim().to_string();
    if killed {
        return Ok((false, format!("TIMEOUT after {}s. {shown}", timeout.as_secs())));
    }
    Ok((success && printed_nonce, shown))
}

fn nonce() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u32(std::process::id());
    let a = h.finish();
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(a);
    format!("{:016x}{:016x}", a, h2.finish())
}

fn build_prompt(ws: &Workspace, arm: &Arm, task: &Task) -> Result<String> {
    if let Some(p) = &arm.prompt_override {
        return Ok(p.clone());
    }
    let base = match (&task.prompt, &task.prompt_file) {
        (Some(p), _) => p.clone(),
        (None, Some(f)) => std::fs::read_to_string(ws.resolve(f))
            .with_context(|| format!("reading task prompt {}", f.display()))?,
        (None, None) => match (&ws.cfg.prompt.file, &ws.cfg.prompt.inline) {
            (Some(f), _) => std::fs::read_to_string(ws.resolve(f))
                .with_context(|| format!("reading prompt file {}", f.display()))?,
            (None, Some(s)) => s.clone(),
            (None, None) => bail!("task '{}' has no prompt and [prompt] is empty", task.id),
        },
    };
    if arm.context == ContextMode::Prepend {
        let f = arm.context_file.as_ref().context("context = prepend but no context_file")?;
        let ctx = std::fs::read_to_string(ws.resolve(f))
            .with_context(|| format!("reading context {}", f.display()))?;
        Ok(format!(
            "You are given this system's context. Use it as background for the task below.\n\n<context>\n{ctx}\n</context>\n\n---\n\n{base}"
        ))
    } else {
        Ok(base)
    }
}

/// Spawn in its own process group, wait up to `timeout`, then kill the whole
/// group: on timeout, and also after a normal exit, so background processes
/// the agent started cannot outlive the run. Returns (timed_out, success).
pub fn run_group(cmd: &mut Command, timeout: Duration) -> Result<(bool, bool)> {
    let child = cmd.spawn().context("spawning sandbox-exec")?;
    wait_group(child, timeout)
}

fn wait_group(mut child: std::process::Child, timeout: Duration) -> Result<(bool, bool)> {
    let pgid = child.id();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            kill_group(pgid);
            return Ok((false, status.success()));
        }
        if start.elapsed() >= timeout {
            kill_group(pgid);
            let _ = child.wait();
            return Ok((true, false));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn kill_matching(dir: &Path) {
    let _ = Command::new("/usr/bin/pkill")
        .args(["-KILL", "-f"])
        .arg(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn kill_group(pgid: u32) {
    let _ = Command::new("/bin/kill")
        .args(["-KILL", &format!("-{pgid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Authenticate the clean config dir once, interactively (not jailed).
pub fn login(ws: &Workspace) -> Result<()> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        bail!("`cleanroom login` needs a real terminal (claude falls back to print mode without one). Run it in a terminal window, or skip it: export CLAUDE_CODE_OAUTH_TOKEN (from `claude setup-token`) or ANTHROPIC_API_KEY.");
    }
    ws.ensure_clean_config()?;
    let dir = ws.clean_config_dir();
    eprintln!("Authenticating the isolated config dir: {}", dir.display());
    eprintln!("A fresh Claude will open. Run `/login`, finish in the browser, then `/exit`.");
    let status = Command::new("claude")
        .env("CLAUDE_CONFIG_DIR", &dir)
        .status()
        .context("launching claude for login (is `claude` on PATH?)")?;
    if !status.success() {
        bail!("claude exited with a non-zero status");
    }
    Ok(())
}

/// Build one arm's clone and jail without running (for inspection).
pub fn prepare(ws: &Workspace, arm_id: &str) -> Result<PathBuf> {
    let arm = ws.require_arm(arm_id)?.clone();
    clone::build(ws, &arm, !ws.cfg.tasks.is_empty())?;
    jail::write(ws, &arm)
}

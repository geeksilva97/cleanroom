//! Run arms × reps sequentially, each `claude` jailed by `sandbox-exec` and
//! pointed at the clean, memory-free config dir.

use crate::config::{Arm, Task};
use crate::workspace::Workspace;
use crate::{audit, clone, jail, streamjson};
use anyhow::{bail, Context, Result};
use std::fs::File;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

pub fn run_experiment(
    ws: &Workspace,
    only_arm: Option<&str>,
    only_task: Option<&str>,
    only_rep: Option<u32>,
) -> Result<()> {
    ws.ensure_clean_config()?;
    let reps = ws.cfg.experiment.reps;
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
    let has_tasks = !ws.cfg.tasks.is_empty();

    for arm in &arms {
        jail::write(ws, arm)?;
        for task in &tasks {
            for &rep in &reps_iter {
                // A fresh clone for every run: task runs edit the tree, so a
                // rep must never see an earlier rep's changes.
                clone::build(ws, arm, has_tasks)?;
                run_one(ws, arm, task, rep)?;
            }
        }
    }
    Ok(())
}

fn run_one(ws: &Workspace, arm: &Arm, task: &Task, rep: u32) -> Result<()> {
    let prompt = build_prompt(ws, arm, task)?;
    let jail_path = ws.jail_file(&arm.id);
    let cwd = ws.clone_app(&arm.id);
    let stem = ws.run_stem(&arm.id, &task.id, rep);
    let jsonl = stem.with_extension("jsonl");
    let errf = stem.with_extension("err");

    let mut cmd = Command::new("sandbox-exec");
    cmd.arg("-f").arg(&jail_path);
    cmd.arg("claude").arg("-p").arg(&prompt);
    cmd.arg("--model").arg(&ws.cfg.experiment.model);
    cmd.arg("--strict-mcp-config");
    cmd.arg("--mcp-config").arg(ws.empty_mcp());
    if let Some(b) = ws.cfg.experiment.max_budget_usd {
        cmd.arg("--max-budget-usd").arg(format!("{b}"));
    }
    match arm.tools.as_str() {
        "allow" => {
            cmd.arg("--allowedTools");
            for t in &arm.allow_tools {
                cmd.arg(t);
            }
        }
        _ => {
            let deny = serde_json::json!({"permissions": {"deny": arm.deny_tools}});
            cmd.arg("--settings").arg(deny.to_string());
        }
    }
    cmd.arg("--output-format").arg("stream-json").arg("--verbose");
    cmd.current_dir(&cwd);
    cmd.env("CLAUDE_CONFIG_DIR", ws.clean_config_dir());
    cmd.stdout(File::create(&jsonl)?);
    cmd.stderr(File::create(&errf)?);

    let timeout = Duration::from_secs(ws.cfg.experiment.timeout_secs);
    let label = if task.is_implicit() {
        arm.id.clone()
    } else {
        format!("{}/{}", arm.id, task.id)
    };
    let killed = spawn_with_timeout(&mut cmd, timeout)
        .with_context(|| format!("running {label} rep {rep}"))?;

    // parse + audit
    let out = streamjson::parse(&jsonl, &ws.cfg.findings.markers)?;
    std::fs::write(stem.with_extension("md"), &out.result)?;
    let report = audit::run(&out, &ws.cfg.audit);
    let clean = report.clean() && out.completed && !killed;

    let mut audit_json = serde_json::json!({
        "arm": arm.id,
        "rep": rep,
        "completed": out.completed,
        "timed_out": killed,
        "findings": out.findings.len(),
        "tools": out.tools,
        "memory_leak": report.hook_fired,
        "answer_key_leaks": report.leaks,
        "clean": clean,
        "num_turns": out.num_turns,
        "cost_usd": out.cost_usd,
    });

    let mut task_summary = String::new();
    if !task.is_implicit() {
        let outcome = score_task(ws, task, &cwd, &out, &stem)?;
        task_summary = format!(
            " index={} found={} applied={}",
            yn(outcome.index_read),
            yn(outcome.found),
            yn(outcome.applied)
        );
        let o = audit_json.as_object_mut().unwrap();
        o.insert("task".into(), task.id.clone().into());
        o.insert("index_read".into(), outcome.index_read.into());
        o.insert("found".into(), outcome.found.into());
        o.insert("applied".into(), outcome.applied.into());
        o.insert("check_output".into(), outcome.check_output.into());
        o.insert("reads".into(), serde_json::json!(out.reads));
        o.insert("bash".into(), serde_json::json!(out.bash));
        o.insert("greps".into(), serde_json::json!(out.greps));
    }
    std::fs::write(
        stem.with_extension("audit.json"),
        serde_json::to_string_pretty(&audit_json)?,
    )?;

    if out.result.contains("Not logged in") || out.result.contains("Please run /login") {
        eprintln!(
            "  ! the clean config dir is not authenticated.\n    Run `cleanroom login` once, or export ANTHROPIC_API_KEY."
        );
    }
    let flag = if !report.clean() {
        "  ⚠ CONTAMINATED"
    } else if !out.completed || killed {
        "  ⚠ incomplete"
    } else {
        "  ✓ clean"
    };
    if task.is_implicit() {
        println!(
            "{:<18} rep {}  findings={:<3} mem_leak={} key_leaks={}{}",
            label,
            rep,
            out.findings.len(),
            report.hook_fired,
            report.leaks.len(),
            flag
        );
    } else {
        println!(
            "{:<28} rep {} {} turns={} cost=${:.2}{}",
            label,
            rep,
            task_summary,
            out.num_turns.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
            out.cost_usd.unwrap_or(0.0),
            flag
        );
    }
    Ok(())
}

fn yn(b: bool) -> &'static str {
    if b {
        "Y"
    } else {
        "n"
    }
}

struct TaskOutcome {
    index_read: bool,
    found: bool,
    applied: bool,
    check_output: String,
}

/// Score one task run: did the agent open the index, open a relevant doc,
/// and does the resulting tree pass the task's deterministic check?
fn score_task(
    ws: &Workspace,
    task: &Task,
    clone_dir: &std::path::Path,
    out: &streamjson::RunOutput,
    stem: &std::path::Path,
) -> Result<TaskOutcome> {
    let index_read = ws.cfg.tracking.index_paths.iter().any(|p| out.opened(p));
    let found = task.found_paths.iter().any(|p| out.opened(p));

    let diff = clone::diff_vs_baseline(clone_dir).unwrap_or_default();
    std::fs::write(stem.with_extension("diff"), &diff)?;

    let (applied, check_output) = match &task.check {
        None => (false, String::new()),
        Some(check) => {
            let o = Command::new("sh")
                .arg("-c")
                .arg(check)
                .current_dir(clone_dir)
                .env("CLEANROOM_CLONE", clone_dir)
                .env("CLEANROOM_EXPERIMENT", &ws.root)
                .output()
                .with_context(|| format!("running check for task {}", task.id))?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            (o.status.success(), text.trim().to_string())
        }
    };
    Ok(TaskOutcome {
        index_read,
        found,
        applied,
        check_output,
    })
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
    if arm.context == "prepend" {
        let f = arm
            .context_file
            .as_ref()
            .context("arm.context = prepend but no context_file")?;
        let ctx = std::fs::read_to_string(ws.resolve(f))
            .with_context(|| format!("reading context {}", f.display()))?;
        Ok(format!(
            "You are given this system's context. Use it to guide your review.\n\n<context>\n{ctx}\n</context>\n\n---\n\n{base}"
        ))
    } else {
        Ok(base)
    }
}

/// Spawn, wait up to `timeout`, kill if exceeded. Returns true if it was killed.
fn spawn_with_timeout(cmd: &mut Command, timeout: Duration) -> Result<bool> {
    let mut child = cmd.spawn().context("spawning sandbox-exec/claude")?;
    let start = Instant::now();
    loop {
        if let Some(_status) = child.try_wait()? {
            return Ok(false);
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Authenticate the clean, memory-free config dir once, interactively.
/// Launches `claude` with CLAUDE_CONFIG_DIR set; the user runs /login and exits.
pub fn login(ws: &Workspace) -> Result<()> {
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

/// Produce only the jail + clone for an arm, without running (for inspection).
pub fn prepare(ws: &Workspace, arm_id: &str) -> Result<PathBuf> {
    let arm = ws.require_arm(arm_id)?.clone();
    clone::build(ws, &arm, !ws.cfg.tasks.is_empty())?;
    jail::write(ws, &arm)
}

//! Score each run's findings against the ground-truth threats: a keyword
//! pre-pass seeds a sandboxed LLM-judge that assigns found / partial / missed.

use crate::config::{GroundTruth, Scoring};
use crate::workspace::Workspace;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Serialize, Deserialize)]
pub struct Verdict {
    pub id: String,
    pub verdict: String, // found | partial | missed
    #[serde(default)]
    pub evidence: String,
}

pub fn score_experiment(ws: &Workspace) -> Result<()> {
    if !ws.cfg.tasks.is_empty() {
        println!("task experiment: runs are scored as they finish (found / applied). Use `cleanroom report`.");
        return Ok(());
    }
    let scoring = ws
        .cfg
        .scoring
        .as_ref()
        .context("no [scoring] section in experiment.toml")?;
    let gt = GroundTruth::load(&ws.resolve(&scoring.ground_truth))?;
    ws.ensure_clean_config()?;
    std::fs::create_dir_all(ws.scores_dir())?;

    for arm in &ws.cfg.arms {
        for rep in 1..=ws.cfg.experiment.reps {
            let md = ws.run_stem(&arm.id, "", rep).with_extension("md");
            if !md.exists() {
                continue;
            }
            let findings = std::fs::read_to_string(&md)?;
            if findings.trim().is_empty() {
                continue;
            }
            let verdicts = judge(ws, scoring, &gt, &findings)?;
            let dst = ws.scores_dir().join(format!("{}-r{}.json", arm.id, rep));
            std::fs::write(&dst, serde_json::to_string_pretty(&verdicts)?)?;
            let found = verdicts.iter().filter(|v| v.verdict == "found").count();
            let part = verdicts.iter().filter(|v| v.verdict == "partial").count();
            println!(
                "{:<18} rep {}  found={} partial={} / {}",
                arm.id,
                rep,
                found,
                part,
                gt.threats.len()
            );
        }
    }
    Ok(())
}

fn judge(
    ws: &Workspace,
    scoring: &Scoring,
    gt: &GroundTruth,
    findings: &str,
) -> Result<Vec<Verdict>> {
    let mut list = String::new();
    for t in &gt.threats {
        let kw = if t.keywords.is_empty() {
            String::new()
        } else {
            format!(" (keywords: {})", t.keywords.join(", "))
        };
        list.push_str(&format!("- {}: {}{}\n", t.id, t.title, kw));
    }
    let prompt = format!(
        "You are scoring a security scan against a ground-truth threat list. For EACH \
ground-truth threat, decide whether the scan FOUND it (clearly described the same \
issue), PARTIALLY found it (named a piece but not the full threat), or MISSED it. \
Judge by substance, not wording.\n\n\
GROUND-TRUTH THREATS:\n{list}\n\
SCAN FINDINGS:\n{findings}\n\n\
Output ONLY a JSON array, one object per threat id, nothing else:\n\
[{{\"id\":\"T1\",\"verdict\":\"found|partial|missed\",\"evidence\":\"short quote or empty\"}}]"
    );

    let raw = claude_json(ws, &scoring.judge_model, &prompt)?;
    parse_verdicts(&raw)
}

/// Run `claude` (no jail needed — pure text reasoning) with the clean config
/// and no MCP, returning the result text.
fn claude_json(ws: &Workspace, model: &str, prompt: &str) -> Result<String> {
    let out = ws.work.join("judge.jsonl");
    let mut cmd = Command::new("claude");
    cmd.arg("-p").arg(prompt);
    cmd.arg("--model").arg(model);
    cmd.arg("--strict-mcp-config").arg("--mcp-config").arg(ws.empty_mcp());
    cmd.arg("--output-format").arg("stream-json").arg("--verbose");
    cmd.env("CLAUDE_CONFIG_DIR", ws.clean_config_dir());
    cmd.stdout(File::create(&out)?);
    cmd.stderr(std::process::Stdio::null());

    let mut child = cmd.spawn().context("spawning judge claude")?;
    let start = Instant::now();
    let timeout = Duration::from_secs(300);
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    // extract result text
    let text = std::fs::read_to_string(&out)?;
    let mut result = String::new();
    for line in text.lines() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
            if v.get("type").and_then(|x| x.as_str()) == Some("result") {
                if let Some(r) = v.get("result").and_then(|x| x.as_str()) {
                    result = r.to_string();
                }
            }
        }
    }
    Ok(result)
}

fn parse_verdicts(raw: &str) -> Result<Vec<Verdict>> {
    let start = raw.find('[');
    let end = raw.rfind(']');
    match (start, end) {
        (Some(s), Some(e)) if e > s => {
            let json = &raw[s..=e];
            let v: Vec<Verdict> =
                serde_json::from_str(json).context("parsing judge JSON verdicts")?;
            Ok(v)
        }
        _ => bail!("judge did not return a JSON array"),
    }
}

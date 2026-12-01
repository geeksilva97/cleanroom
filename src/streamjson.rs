//! Parse Claude Code `--output-format stream-json` transcripts.

use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Default)]
pub struct RunOutput {
    /// Final result text, or a fallback of concatenated assistant text.
    pub result: String,
    pub findings: Vec<String>,
    pub tools: BTreeMap<String, u32>,
    /// Serialized system+user (context-side) messages, for the leak audit.
    pub context: String,
    /// True if any SessionStart hook injected context (a memory-isolation breach).
    pub hook_fired: bool,
    pub completed: bool,
    /// `file_path` of every Read call, in order.
    pub reads: Vec<String>,
    /// `command` of every Bash call, in order.
    pub bash: Vec<String>,
    /// "pattern @ path" of every Grep call, in order.
    pub greps: Vec<String>,
    pub num_turns: Option<u64>,
    pub cost_usd: Option<f64>,
}

impl RunOutput {
    /// Did the agent open `rel` (a clone-relative path), either with the Read
    /// tool or by naming the file in a shell command (`cat`, `sed -n`, ...)?
    /// A Grep hit does not count: it shows matching lines, not the document.
    pub fn opened(&self, rel: &str) -> bool {
        let rel = rel.trim_start_matches("./");
        let file = rel.rsplit('/').next().unwrap_or(rel);
        self.reads.iter().any(|r| r.ends_with(rel))
            || self.bash.iter().any(|c| c.contains(file))
    }
}

pub fn parse(path: &Path, markers: &[String]) -> Result<RunOutput> {
    let text = std::fs::read_to_string(path)?;
    let mut out = RunOutput::default();
    let mut assistant_text = String::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let v: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let ty = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        match ty {
            "result" => {
                out.completed = true;
                if let Some(r) = v.get("result").and_then(|x| x.as_str()) {
                    out.result = r.to_string();
                }
                out.num_turns = v.get("num_turns").and_then(|x| x.as_u64());
                out.cost_usd = v.get("total_cost_usd").and_then(|x| x.as_f64());
            }
            "assistant" => {
                if let Some(content) = v
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_array())
                {
                    for c in content {
                        match c.get("type").and_then(|x| x.as_str()) {
                            Some("text") => {
                                if let Some(t) = c.get("text").and_then(|x| x.as_str()) {
                                    assistant_text.push_str(t);
                                    assistant_text.push('\n');
                                }
                            }
                            Some("tool_use") => {
                                if let Some(n) = c.get("name").and_then(|x| x.as_str()) {
                                    *out.tools.entry(n.to_string()).or_insert(0) += 1;
                                    let input = c.get("input");
                                    let field = |k: &str| {
                                        input
                                            .and_then(|i| i.get(k))
                                            .and_then(|x| x.as_str())
                                            .unwrap_or("")
                                            .to_string()
                                    };
                                    match n {
                                        "Read" => out.reads.push(field("file_path")),
                                        "Bash" => out.bash.push(field("command")),
                                        "Grep" => out
                                            .greps
                                            .push(format!("{} @ {}", field("pattern"), field("path"))),
                                        _ => {}
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            "system" => {
                out.context.push_str(line);
                out.context.push('\n');
                let sub = v.get("subtype").and_then(|x| x.as_str()).unwrap_or("");
                // A SessionStart hook that produced output = memory/context injection.
                if sub.contains("hook") || line.contains("additionalContext") {
                    out.hook_fired = true;
                }
            }
            "user" => {
                out.context.push_str(line);
                out.context.push('\n');
            }
            _ => {}
        }
    }

    // Prefer the final result; fall back to assistant text (some skills write
    // findings into the stream, not the result field).
    let body = if out.result.trim().is_empty() {
        assistant_text.clone()
    } else {
        out.result.clone()
    };
    if out.result.trim().is_empty() {
        out.result = body.clone();
    }
    out.findings = extract_findings(&body, markers);
    Ok(out)
}

fn extract_findings(body: &str, markers: &[String]) -> Vec<String> {
    body.lines()
        .filter(|l| markers.iter().any(|m| l.starts_with(m.as_str())))
        .map(|l| l.trim().to_string())
        .collect()
}

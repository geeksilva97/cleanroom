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
    /// Text of every tool result the agent received, newline-joined. This is
    /// what actually reached the agent from files and commands.
    pub tool_text: String,
    /// True if any hook ran (requires --include-hook-events).
    pub hook_fired: bool,
    /// A `result` event arrived with subtype "success" and is_error false.
    pub completed: bool,
    pub result_subtype: Option<String>,
    pub is_error: bool,
    pub permission_denials: usize,
    /// `file_path` of every Read call, in order.
    pub reads: Vec<String>,
    /// `command` of every Bash call, in order.
    pub bash: Vec<String>,
    /// "pattern @ path" of every Grep call, in order.
    pub greps: Vec<String>,
    pub num_turns: Option<u64>,
    pub cost_usd: Option<f64>,
    /// Selected fields of the `system/init` event (tools, skills, plugins,
    /// MCP servers, memory paths, model, permission mode).
    pub init: serde_json::Map<String, Value>,
}

impl RunOutput {
    /// Did any tool result contain `needle` (whitespace-trimmed, exact case)?
    pub fn saw_text(&self, needle: &str) -> bool {
        let n = needle.trim();
        !n.is_empty() && self.tool_text.contains(n)
    }

    /// Fallback "did the agent open `rel`": a Read whose path ends at a path
    /// boundary with `rel`, or a shell command naming the file. Prefer
    /// `saw_text`, which also catches globs and loops.
    pub fn opened(&self, rel: &str) -> bool {
        let rel = rel.trim_start_matches("./");
        let file = rel.rsplit('/').next().unwrap_or(rel);
        self.reads.iter().any(|r| r == rel || r.ends_with(&format!("/{rel}")))
            || self.bash.iter().any(|c| c.contains(file))
    }

    pub fn auth_error(&self) -> bool {
        const SIGNS: &[&str] = &[
            "Not logged in",
            "Please run /login",
            "Invalid API key",
            "OAuth token",
            "authentication_error",
            "claude setup-token",
        ];
        self.is_error && SIGNS.iter().any(|s| self.result.contains(s))
    }

    /// Errored before doing any work (one turn, nothing spent): the session
    /// never really started, whatever the reason.
    pub fn stillborn(&self) -> bool {
        self.is_error && self.num_turns.unwrap_or(0) <= 1 && self.cost_usd.unwrap_or(0.0) == 0.0
    }
}

const INIT_KEYS: &[&str] = &[
    "tools", "skills", "slash_commands", "plugins", "mcp_servers", "memory_paths",
    "model", "permissionMode", "cwd", "claude_code_version",
];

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
                out.result_subtype = v.get("subtype").and_then(|x| x.as_str()).map(String::from);
                out.is_error = v.get("is_error").and_then(|x| x.as_bool()).unwrap_or(false);
                out.completed = out.result_subtype.as_deref() == Some("success") && !out.is_error;
                out.permission_denials = v
                    .get("permission_denials")
                    .and_then(|x| x.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0);
                if let Some(r) = v.get("result").and_then(|x| x.as_str()) {
                    out.result = r.to_string();
                }
                out.num_turns = v.get("num_turns").and_then(|x| x.as_u64());
                out.cost_usd = v.get("total_cost_usd").and_then(|x| x.as_f64());
            }
            "assistant" => {
                for c in content_blocks(&v) {
                    match c.get("type").and_then(|x| x.as_str()) {
                        Some("text") => {
                            if let Some(t) = c.get("text").and_then(|x| x.as_str()) {
                                assistant_text.push_str(t);
                                assistant_text.push('\n');
                            }
                        }
                        Some("tool_use") => record_tool_use(&mut out, c),
                        _ => {}
                    }
                }
            }
            "system" => {
                out.context.push_str(line);
                out.context.push('\n');
                let sub = v.get("subtype").and_then(|x| x.as_str()).unwrap_or("");
                if sub == "init" {
                    if let Some(o) = v.as_object() {
                        for k in INIT_KEYS {
                            if let Some(x) = o.get(*k) {
                                out.init.insert((*k).to_string(), x.clone());
                            }
                        }
                    }
                }
                if sub.contains("hook") {
                    out.hook_fired = true;
                }
            }
            "user" => {
                out.context.push_str(line);
                out.context.push('\n');
                for c in content_blocks(&v) {
                    if c.get("type").and_then(|x| x.as_str()) == Some("tool_result") {
                        push_tool_result_text(&mut out.tool_text, c.get("content"));
                    }
                }
            }
            _ => {}
        }
    }

    if out.result.trim().is_empty() {
        out.result = assistant_text;
    }
    out.findings = out
        .result
        .lines()
        .filter(|l| markers.iter().any(|m| l.starts_with(m.as_str())))
        .map(|l| l.trim().to_string())
        .collect();
    Ok(out)
}

fn content_blocks(v: &Value) -> Vec<&Value> {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_array())
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn record_tool_use(out: &mut RunOutput, c: &Value) {
    let Some(n) = c.get("name").and_then(|x| x.as_str()) else { return };
    *out.tools.entry(n.to_string()).or_insert(0) += 1;
    let field = |k: &str| {
        c.get("input")
            .and_then(|i| i.get(k))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    match n {
        "Read" => out.reads.push(field("file_path")),
        "Bash" => out.bash.push(field("command")),
        "Grep" => out.greps.push(format!("{} @ {}", field("pattern"), field("path"))),
        _ => {}
    }
}

fn push_tool_result_text(buf: &mut String, content: Option<&Value>) {
    match content {
        Some(Value::String(s)) => {
            buf.push_str(s);
            buf.push('\n');
        }
        Some(Value::Array(items)) => {
            for i in items {
                if let Some(t) = i.get("text").and_then(|x| x.as_str()) {
                    buf.push_str(t);
                    buf.push('\n');
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(s: &str) -> RunOutput {
        let dir = std::env::temp_dir().join(format!("cleanroom-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{}.jsonl", s.len()));
        std::fs::write(&p, s).unwrap();
        let out = parse(&p, &["### ".to_string()]).unwrap();
        std::fs::remove_file(&p).ok();
        out
    }

    #[test]
    fn success_and_errors() {
        let ok = parse_str(r#"{"type":"result","subtype":"success","is_error":false,"result":"done","num_turns":3,"total_cost_usd":0.1}"#);
        assert!(ok.completed && !ok.auth_error());
        assert_eq!(ok.num_turns, Some(3));
        let budget = parse_str(r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true}"#);
        assert!(!budget.completed);
        let auth = parse_str(r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#);
        assert!(!auth.completed && auth.auth_error());
        let expired = parse_str(r#"{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"Failed to refresh OAuth token: can't save to the Keychain. If sandboxed, use `claude setup-token`."}"#);
        assert!(expired.auth_error() && expired.stillborn());
        assert!(!ok.stillborn());
    }

    #[test]
    fn tool_results_are_searchable_including_globs() {
        let s = [
            r##"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cd docs/decisions; cat 0006* 0014*"}}]}}"##,
            r##"{"type":"user","message":{"content":[{"type":"tool_result","content":"# 0014. Catalog data access\nNever read product data from `src/legacy/`"}]}}"##,
            r##"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"text","text":"     1→# Decision index"}]}]}}"##,
        ]
        .join("\n");
        let out = parse_str(&s);
        assert!(out.saw_text("Never read product data from `src/legacy/`"));
        assert!(out.saw_text("# Decision index"));
        assert!(!out.saw_text("Money representation"));
        assert!(!out.opened("docs/decisions/0014-catalog-data-access.md"));
    }

    #[test]
    fn opened_requires_a_path_boundary() {
        let s = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"/x/olddocs/INDEX.md"}}]}}"#;
        let out = parse_str(s);
        assert!(!out.opened("docs/INDEX.md"));
        assert!(out.opened("olddocs/INDEX.md"));
    }

    #[test]
    fn hooks_and_init_are_recorded() {
        let s = [
            r#"{"type":"system","subtype":"init","tools":["Read"],"plugins":[],"memory_paths":{"auto":"/m"}}"#,
            r#"{"type":"system","subtype":"hook_started","hook_name":"SessionStart"}"#,
        ]
        .join("\n");
        let out = parse_str(&s);
        assert!(out.hook_fired);
        assert_eq!(out.init["tools"], serde_json::json!(["Read"]));
    }
}

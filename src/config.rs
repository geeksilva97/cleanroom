//! Experiment configuration: one `experiment.toml` fully describes an experiment.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub experiment: Experiment,
    pub target: Target,
    #[serde(default)]
    pub isolation: Isolation,
    #[serde(default)]
    pub audit: Audit,
    #[serde(default)]
    pub findings: Findings,
    #[serde(default)]
    pub prompt: Prompt,
    #[serde(default)]
    pub scoring: Option<Scoring>,
    #[serde(rename = "arm")]
    pub arms: Vec<Arm>,
    /// Implementation tasks. When present, every arm runs every task, each
    /// run in a fresh clone, and runs are scored by what the agent read
    /// (`found_paths`) and by a deterministic `check` on the resulting tree.
    #[serde(default, rename = "task")]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub tracking: Tracking,
}

#[derive(Debug, Deserialize)]
pub struct Experiment {
    pub name: String,
    #[serde(default = "d_model")]
    pub model: String,
    #[serde(default = "d_reps")]
    pub reps: u32,
    #[serde(default = "d_timeout")]
    pub timeout_secs: u64,
    /// Per-run spend cap passed to `claude --max-budget-usd`.
    #[serde(default)]
    pub max_budget_usd: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct Target {
    /// Source repository to clone from (clean, source-only).
    pub source: PathBuf,
    /// "git-archive" (tracked files only, no history) or "copy".
    #[serde(default = "d_method")]
    pub method: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct Isolation {
    /// Extra absolute paths the sandbox denies reading. The always-on denies
    /// (the real ~/.claude, memory, the source tree) are added automatically.
    #[serde(default)]
    pub deny: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Audit {
    /// Answer-key terms that must NOT appear in any run's injected context.
    #[serde(default)]
    pub leak_terms: Vec<String>,
    /// Substrings to ignore even if a leak term matches inside them
    /// (e.g. a skill's registry name rather than its content).
    #[serde(default)]
    pub allow_terms: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Findings {
    /// Line-start markers that denote one finding in a run's output.
    #[serde(default = "d_markers")]
    pub markers: Vec<String>,
}
impl Default for Findings {
    fn default() -> Self {
        Self { markers: d_markers() }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Prompt {
    #[serde(default)]
    pub file: Option<PathBuf>,
    #[serde(default)]
    pub inline: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Scoring {
    pub ground_truth: PathBuf,
    #[serde(default = "d_model")]
    pub judge_model: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Arm {
    pub id: String,
    /// "none" | "prepend" | "on-disk"
    #[serde(default = "d_ctx")]
    pub context: String,
    #[serde(default)]
    pub context_file: Option<PathBuf>,
    /// Where an "on-disk" context file lands inside the clone (relative path).
    #[serde(default)]
    pub context_dest: Option<String>,
    /// Replace the whole prompt (e.g. "/security-review").
    #[serde(default)]
    pub prompt_override: Option<String>,
    /// Wrap the clone in a synthetic git repo (app as a branch vs an empty
    /// baseline, with a local origin/HEAD ref) for diff-based skills.
    #[serde(default)]
    pub git_diff: bool,
    /// Extra deny paths just for this arm.
    #[serde(default)]
    pub deny_extra: Vec<String>,
    /// A directory whose contents are copied over the clone root (e.g. a
    /// CLAUDE.md plus docs/INDEX.md). Applied after `on-disk` context.
    #[serde(default)]
    pub overlay: Option<PathBuf>,
    /// Tool policy: "deny" (block the listed tools) or "allow" (only the listed).
    #[serde(default = "d_tools")]
    pub tools: String,
    #[serde(default = "d_deny_tools")]
    pub deny_tools: Vec<String>,
    #[serde(default = "d_allow_tools")]
    pub allow_tools: Vec<String>,
}

// ---- tasks ----

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Task {
    /// Empty id = the implicit single task of a scan experiment (uses [prompt]).
    pub id: String,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub prompt_file: Option<PathBuf>,
    /// Clone-relative paths whose being read counts as "found" (any one).
    #[serde(default)]
    pub found_paths: Vec<String>,
    /// Shell command run in the clone after the agent finishes; exit 0 means
    /// the rule was applied. Gets CLEANROOM_CLONE and CLEANROOM_EXPERIMENT.
    #[serde(default)]
    pub check: Option<String>,
}

impl Task {
    pub fn is_implicit(&self) -> bool {
        self.id.is_empty()
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Tracking {
    /// Clone-relative paths that count as "read the index".
    #[serde(default)]
    pub index_paths: Vec<String>,
}

// ---- ground truth (separate file) ----

#[derive(Debug, Deserialize)]
pub struct GroundTruth {
    #[serde(rename = "threat")]
    pub threats: Vec<Threat>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Threat {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub severity: Option<String>,
}

// ---- defaults ----

fn d_model() -> String {
    "sonnet".into()
}
fn d_reps() -> u32 {
    3
}
fn d_timeout() -> u64 {
    900
}
fn d_method() -> String {
    "copy".into()
}
fn d_ctx() -> String {
    "none".into()
}
fn d_tools() -> String {
    "deny".into()
}
fn d_markers() -> Vec<String> {
    vec!["### ".into(), "# Vuln".into()]
}
fn d_deny_tools() -> Vec<String> {
    ["Bash", "Task", "Agent", "WebFetch", "WebSearch", "Edit", "Write", "NotebookEdit"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}
fn d_allow_tools() -> Vec<String> {
    ["Read", "Grep", "Glob", "Bash", "Task", "TodoWrite", "Write", "Edit", "BashOutput"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        let cfg: Config = toml::from_str(&text)
            .with_context(|| format!("parsing config {}", path.display()))?;
        Ok(cfg)
    }

    /// The tasks to run: the configured ones, or one implicit task that
    /// uses the experiment-wide [prompt] (the scan-experiment shape).
    pub fn tasks_or_implicit(&self) -> Vec<Task> {
        if self.tasks.is_empty() {
            vec![Task::default()]
        } else {
            self.tasks.clone()
        }
    }

    pub fn arm(&self, id: &str) -> Option<&Arm> {
        self.arms.iter().find(|a| a.id == id)
    }
}

impl GroundTruth {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading ground truth {}", path.display()))?;
        let gt: GroundTruth = toml::from_str(&text)
            .with_context(|| format!("parsing ground truth {}", path.display()))?;
        Ok(gt)
    }
}

//! Experiment configuration: one `experiment.toml` fully describes an experiment.
//! Unknown keys and unknown enum values are errors, and `validate` rejects
//! combinations that would silently produce meaningless runs.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// Implementation tasks. When present, every arm runs every task, each run
    /// in a fresh clone, scored by what reached the agent (`found_text`) and by
    /// a deterministic `check` on the resulting tree.
    #[serde(default, rename = "task")]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub tracking: Tracking,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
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
    #[serde(default = "d_check_timeout")]
    pub check_timeout_secs: u64,
    /// The isolated Claude config dir (holds the login). Default: inside the
    /// work dir. Point several experiments at one path to share one login;
    /// a lock file keeps two runs from using it at once.
    #[serde(default)]
    pub claude_config: Option<String>,
    /// Where clones, runs and scores go. Default: `$TMPDIR/cleanroom/<name>`.
    #[serde(default)]
    pub work_dir: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    /// `git archive HEAD`: tracked files only, no history.
    #[default]
    GitArchive,
    /// A plain copy of the directory, minus `.git`, `.claude`, `CLAUDE.local.md`
    /// and `.env*` anywhere in the tree.
    Copy,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Source repository or directory to clone from.
    pub source: PathBuf,
    #[serde(default)]
    pub method: Method,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Isolation {
    /// Extra paths the agent may neither read nor write. `$HOME`, `/tmp`, the
    /// per-user temp folders and the work dir are always denied.
    #[serde(default)]
    pub deny: Vec<String>,
    /// Paths the agent may read even though they sit in a denied area, e.g. a
    /// toolchain under `$HOME`. The claude binary is allowed automatically.
    #[serde(default)]
    pub allow_read: Vec<String>,
    /// Directories prepended to the agent's PATH (and made readable). Point
    /// these at real binaries, not version-manager shims.
    #[serde(default)]
    pub path: Vec<String>,
    /// Commands (run with your shell, outside the jail) that print the real
    /// path of a binary the agent needs, e.g. `node -p process.execPath`.
    /// The binary's directory goes on PATH and its install prefix (the parent
    /// of that directory) becomes readable. Sees through version-manager shims.
    #[serde(default)]
    pub resolve: Vec<String>,
    /// Names of environment variables passed through to the agent. Everything
    /// else is cleared. `ANTHROPIC_API_KEY` passes through when set.
    #[serde(default)]
    pub env: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audit {
    /// Answer-key terms that must NOT appear in any run's context.
    #[serde(default)]
    pub leak_terms: Vec<String>,
    /// Substrings to blank out before matching (e.g. a skill's registry name).
    #[serde(default)]
    pub allow_terms: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Findings {
    /// Line-start markers that denote one finding in a scan run's output.
    #[serde(default = "d_markers")]
    pub markers: Vec<String>,
}
impl Default for Findings {
    fn default() -> Self {
        Self { markers: d_markers() }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompt {
    #[serde(default)]
    pub file: Option<PathBuf>,
    #[serde(default)]
    pub inline: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scoring {
    pub ground_truth: PathBuf,
    #[serde(default = "d_model")]
    pub judge_model: String,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ContextMode {
    #[default]
    None,
    /// The context file is prepended to the prompt (guaranteed in-loop).
    Prepend,
    /// The context file is dropped into the clone (tests whether it is read).
    OnDisk,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Arm {
    pub id: String,
    #[serde(default)]
    pub context: ContextMode,
    #[serde(default)]
    pub context_file: Option<PathBuf>,
    /// Where an `on-disk` context file lands inside the clone (relative path).
    #[serde(default)]
    pub context_dest: Option<String>,
    /// Replace the whole prompt (e.g. "/security-review"). Scan experiments only.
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
    /// CLAUDE.md plus docs). Applied after `on-disk` context.
    #[serde(default)]
    pub overlay: Option<PathBuf>,
    /// The built-in tools that exist for the agent (`claude --tools`), and
    /// are pre-approved. Anything not listed does not exist in the session.
    #[serde(default = "d_tools")]
    pub tools: Vec<String>,
    /// Keep skills and slash commands available (needed for prompt_override
    /// like "/security-review"). Off by default: skills synced to the account
    /// running the experiment would otherwise vary between machines.
    #[serde(default)]
    pub slash_commands: bool,
    /// Whether this arm has an index file at all. Arms without one show "–"
    /// instead of 0 in the index column.
    #[serde(default = "d_true")]
    pub has_index: bool,
}

// ---- tasks ----

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Empty id = the implicit single task of a scan experiment (uses [prompt]).
    pub id: String,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub prompt_file: Option<PathBuf>,
    /// Single-line strings from the doc that holds the rule. "found" means one
    /// of them came back in a tool result: the rule's text reached the agent,
    /// whether through Read, cat, sed, grep or a glob.
    #[serde(default)]
    pub found_text: Vec<String>,
    /// Fallback when no `found_text` is given: clone-relative paths whose
    /// opening counts as "found".
    #[serde(default)]
    pub found_paths: Vec<String>,
    /// Shell command run (jailed, no network) in the clone after the agent
    /// finishes. The rule counts as applied only if it exits 0 AND prints the
    /// nonce cleanroom writes to its stdin. See README.
    #[serde(default)]
    pub check: Option<String>,
}

impl Task {
    pub fn is_implicit(&self) -> bool {
        self.id.is_empty()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tracking {
    /// Single-line strings that only appear in the index file; seeing one in a
    /// tool result counts as "read the index".
    #[serde(default)]
    pub index_text: Vec<String>,
    /// Fallback: clone-relative paths whose opening counts as "read the index".
    #[serde(default)]
    pub index_paths: Vec<String>,
}

// ---- ground truth (separate file) ----

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundTruth {
    #[serde(rename = "threat")]
    pub threats: Vec<Threat>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Threat {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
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
fn d_check_timeout() -> u64 {
    120
}
fn d_true() -> bool {
    true
}
fn d_markers() -> Vec<String> {
    vec!["### ".into(), "# Vuln".into()]
}
fn d_tools() -> Vec<String> {
    ["Read", "Grep", "Glob"].iter().map(|s| s.to_string()).collect()
}

/// Ids become file and directory names: keep them boring.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.contains("__")
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && !id.contains("..")
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        let cfg: Config = toml::from_str(&text)
            .with_context(|| format!("parsing config {}", path.display()))?;
        cfg.validate()
            .with_context(|| format!("invalid config {}", path.display()))?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.experiment.name) {
            bail!("experiment.name '{}' must match [A-Za-z0-9._-]+ (no '__', no '..')", self.experiment.name);
        }
        if self.experiment.reps == 0 {
            bail!("experiment.reps must be at least 1");
        }
        if self.arms.is_empty() {
            bail!("no [[arm]] defined");
        }
        let mut seen = HashSet::new();
        for a in &self.arms {
            if !valid_id(&a.id) {
                bail!("arm id '{}' must match [A-Za-z0-9._-]+ (no '__', no '..')", a.id);
            }
            if !seen.insert(a.id.clone()) {
                bail!("duplicate arm id '{}'", a.id);
            }
            if a.context != ContextMode::None && a.context_file.is_none() {
                bail!("arm '{}': context = {:?} needs context_file", a.id, a.context);
            }
            if let Some(dest) = &a.context_dest {
                let p = Path::new(dest);
                if p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                    bail!("arm '{}': context_dest must be a relative path inside the clone", a.id);
                }
            }
            if !self.tasks.is_empty() {
                if a.prompt_override.is_some() {
                    bail!("arm '{}': prompt_override would replace every task prompt", a.id);
                }
                if !a.tools.iter().any(|t| t == "Edit" || t == "Write") {
                    bail!("arm '{}': task experiments need Edit or Write in `tools`", a.id);
                }
            }
        }
        let mut seen = HashSet::new();
        for t in &self.tasks {
            if !valid_id(&t.id) {
                bail!("task id '{}' must match [A-Za-z0-9._-]+ (no '__', no '..')", t.id);
            }
            if !seen.insert(t.id.clone()) {
                bail!("duplicate task id '{}'", t.id);
            }
            if t.prompt.is_none() && t.prompt_file.is_none() && self.prompt.file.is_none() && self.prompt.inline.is_none() {
                bail!("task '{}' has no prompt", t.id);
            }
            if t.found_text.iter().chain(&self.tracking.index_text).any(|s| s.contains('\n')) {
                bail!("found_text / index_text entries must be single lines");
            }
        }
        if self.tasks.is_empty() && self.prompt.file.is_none() && self.prompt.inline.is_none()
            && self.arms.iter().any(|a| a.prompt_override.is_none())
        {
            bail!("scan experiment needs [prompt] file or inline");
        }
        Ok(())
    }

    /// The tasks to run: the configured ones, or one implicit task that uses
    /// the experiment-wide [prompt] (the scan-experiment shape).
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

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: &str = r#"
[experiment]
name = "t"
[target]
source = "."
[prompt]
inline = "scan"
[[arm]]
id = "cold"
"#;

    #[test]
    fn ids() {
        assert!(valid_id("i3-triggers"));
        assert!(valid_id("t1.v2"));
        assert!(!valid_id(""));
        assert!(!valid_id("a__b"));
        assert!(!valid_id("../x"));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(".hidden"));
    }

    #[test]
    fn minimal_scan_config_parses() {
        let c: Config = toml::from_str(MIN).unwrap();
        c.validate().unwrap();
        assert_eq!(c.target.method, Method::GitArchive);
        assert_eq!(c.arms[0].tools, vec!["Read", "Grep", "Glob"]);
    }

    #[test]
    fn unknown_keys_and_values_are_errors() {
        assert!(toml::from_str::<Config>(&MIN.replace("[[arm]]", "[[tasks]]\nid=\"x\"\n[[arm]]")).is_err());
        assert!(toml::from_str::<Config>(&format!("{MIN}context = \"on_disk\"\n")).is_err());
    }

    #[test]
    fn task_arms_need_edit_tools() {
        let src = format!("{MIN}\n[[task]]\nid = \"t1\"\nprompt = \"do it\"\n");
        let c: Config = toml::from_str(&src).unwrap();
        assert!(c.validate().is_err());
    }
}

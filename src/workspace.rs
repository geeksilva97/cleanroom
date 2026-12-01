//! Computed paths and the clean, memory-free Claude config dir.

use crate::config::{Arm, Config};
use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};

pub struct Workspace {
    pub cfg: Config,
    /// Directory that holds `experiment.toml` (and the context/ground-truth files).
    pub root: PathBuf,
    /// All generated artifacts, OUTSIDE the source tree so the jail can deny it wholesale.
    pub work: PathBuf,
}

impl Workspace {
    pub fn open(config_path: &Path) -> Result<Self> {
        let cfg = Config::load(config_path)?;
        let root = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
            .canonicalize()
            .context("resolving experiment root")?;
        let work = std::env::temp_dir()
            .join("cleanroom")
            .join(&cfg.experiment.name);
        Ok(Self { cfg, root, work })
    }

    /// Resolve a path from the config relative to the experiment root.
    pub fn resolve(&self, p: &Path) -> PathBuf {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.root.join(p)
        }
    }

    pub fn app_name(&self) -> String {
        self.cfg
            .target
            .source
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "app".into())
    }

    pub fn clones_dir(&self) -> PathBuf {
        self.work.join("clones")
    }
    pub fn clone_root(&self, arm: &str) -> PathBuf {
        self.clones_dir().join(arm)
    }
    /// The directory the sandboxed agent runs in (the app itself).
    pub fn clone_app(&self, arm: &str) -> PathBuf {
        self.clone_root(arm).join(self.app_name())
    }
    pub fn jails_dir(&self) -> PathBuf {
        self.work.join("jails")
    }
    pub fn jail_file(&self, arm: &str) -> PathBuf {
        self.jails_dir().join(format!("{arm}.sb"))
    }
    pub fn runs_dir(&self) -> PathBuf {
        self.work.join("runs")
    }
    pub fn scores_dir(&self) -> PathBuf {
        self.work.join("scores")
    }
    /// `{arm}-r{rep}` for scan experiments, `{arm}-{task}-r{rep}` with tasks.
    pub fn run_stem(&self, arm: &str, task: &str, rep: u32) -> PathBuf {
        if task.is_empty() {
            self.runs_dir().join(format!("{arm}-r{rep}"))
        } else {
            self.runs_dir().join(format!("{arm}-{task}-r{rep}"))
        }
    }

    /// The clean CLAUDE_CONFIG_DIR: no user settings, no hooks, no memory.
    pub fn clean_config_dir(&self) -> PathBuf {
        self.work.join("claude-config")
    }
    pub fn empty_mcp(&self) -> PathBuf {
        self.work.join("empty-mcp.json")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for d in [
            &self.work,
            &self.clones_dir(),
            &self.jails_dir(),
            &self.runs_dir(),
            &self.scores_dir(),
            &self.clean_config_dir(),
        ] {
            std::fs::create_dir_all(d)
                .with_context(|| format!("creating {}", d.display()))?;
        }
        Ok(())
    }

    /// Materialize a clean Claude config dir that carries authentication but
    /// none of the user's settings, hooks, memory, or global CLAUDE.md, plus an
    /// empty MCP config so `--strict-mcp-config` loads zero servers.
    pub fn ensure_clean_config(&self) -> Result<()> {
        self.ensure_dirs()?;
        // empty mcp config
        std::fs::write(self.empty_mcp(), "{\"mcpServers\":{}}\n")?;
        // settings.json that explicitly disables hooks and auto-context
        let settings = r#"{
  "hooks": {},
  "includeCoAuthoredBy": false,
  "enableAllProjectMcpServers": false
}
"#;
        std::fs::write(self.clean_config_dir().join("settings.json"), settings)?;
        // carry credentials if they live in a file (macOS normally uses the
        // keychain, which a clean config dir still reaches; this covers the rest)
        if let Ok(home) = std::env::var("HOME") {
            let src = PathBuf::from(&home).join(".claude").join(".credentials.json");
            if src.exists() {
                let dst = self.clean_config_dir().join(".credentials.json");
                std::fs::copy(&src, &dst)
                    .context("copying credentials into clean config dir")?;
            }
        }
        Ok(())
    }

    /// Always-on deny paths: the real ~/.claude (memory, hooks, sessions,
    /// settings) and the source tree. Caller adds user denies and sibling clones.
    pub fn base_denies(&self) -> Result<Vec<PathBuf>> {
        let mut v = Vec::new();
        if let Ok(home) = std::env::var("HOME") {
            v.push(PathBuf::from(&home).join(".claude"));
        }
        let src = self
            .resolve(&self.cfg.target.source)
            .canonicalize()
            .unwrap_or_else(|_| self.resolve(&self.cfg.target.source));
        v.push(src);
        // Earlier runs' transcripts, diffs and scores sit next to the clones;
        // an agent that walks up the tree must not be able to read them.
        v.push(self.runs_dir());
        v.push(self.scores_dir());
        v.push(self.jails_dir());
        Ok(v)
    }

    /// Full deny list for one arm: base denies + configured denies + every
    /// OTHER arm's clone, so no run can read a sibling arm's tree.
    pub fn denies_for(&self, arm: &Arm) -> Result<Vec<PathBuf>> {
        let mut v = self.base_denies()?;
        for d in &self.cfg.isolation.deny {
            v.push(expand(d));
        }
        for d in &arm.deny_extra {
            v.push(expand(d));
        }
        for other in &self.cfg.arms {
            if other.id != arm.id {
                v.push(self.clone_root(&other.id));
            }
        }
        Ok(v)
    }

    pub fn require_arm(&self, id: &str) -> Result<&Arm> {
        self.cfg
            .arm(id)
            .ok_or_else(|| anyhow!("no arm named '{id}' in experiment.toml"))
    }
}

/// Expand a leading `~` to $HOME.
pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(p)
}

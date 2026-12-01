//! Computed paths, the clean Claude config dir, and the agent's environment.

use crate::config::{Arm, Config};
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};

pub struct Workspace {
    pub cfg: Config,
    /// Directory that holds `experiment.toml` (and the files it references).
    pub root: PathBuf,
    /// All generated artifacts, outside the source tree.
    pub work: PathBuf,
    /// Directories of the binaries named by `isolation.resolve`.
    pub bin_dirs: Vec<PathBuf>,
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
        if let Some(c) = &cfg.experiment.claude_config {
            if !expand(c).is_absolute() {
                bail!("experiment.claude_config must be absolute (or start with ~/)");
            }
        }
        let work = match &cfg.experiment.work_dir {
            Some(d) => {
                let p = expand(d);
                if !p.is_absolute() {
                    bail!("experiment.work_dir must be absolute (or start with ~/)");
                }
                p
            }
            None => std::env::temp_dir().join("cleanroom").join(&cfg.experiment.name),
        };
        let bin_dirs = resolve_bins(&cfg.isolation.resolve)?;
        Ok(Self { cfg, root, work, bin_dirs })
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
        self.resolve(&self.cfg.target.source)
            .canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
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
    /// The baseline git dir for task runs. It lives outside the clone, so the
    /// agent can neither read nor rewrite it.
    pub fn baseline_git(&self, arm: &str) -> PathBuf {
        self.work.join("baselines").join(format!("{arm}.git"))
    }
    /// Per-run scratch: the agent's HOME and TMPDIR.
    pub fn run_tmp(&self, arm: &str) -> PathBuf {
        self.work.join("tmp").join(arm)
    }
    pub fn check_tmp(&self) -> PathBuf {
        self.work.join("tmp").join("_check")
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

    /// `{arm}__r{rep}` for scan experiments, `{arm}__{task}__r{rep}` with
    /// tasks. Ids cannot contain `__`, so stems never collide.
    pub fn run_stem(&self, arm: &str, task: &str, rep: u32) -> PathBuf {
        self.runs_dir().join(stem_name(arm, task, rep))
    }

    /// The clean CLAUDE_CONFIG_DIR: authentication, nothing else of yours.
    pub fn clean_config_dir(&self) -> PathBuf {
        match &self.cfg.experiment.claude_config {
            Some(p) => expand(p),
            None => self.work.join("claude-config"),
        }
    }

    /// Hold the config dir for the duration of a run or score: runs reset
    /// its state, so two at once would corrupt each other.
    pub fn lock(&self) -> Result<ConfigLock> {
        self.ensure_dirs()?;
        let path = self.clean_config_dir().join(".cleanroom.lock");
        if let Ok(pid) = std::fs::read_to_string(&path) {
            let alive = std::process::Command::new("/bin/kill")
                .args(["-0", pid.trim()])
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if alive {
                bail!("another cleanroom (pid {}) is using {}", pid.trim(), self.clean_config_dir().display());
            }
            std::fs::remove_file(&path).ok();
        }
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| format!("taking lock {}", path.display()))?;
        use std::io::Write;
        write!(f, "{}", std::process::id())?;
        Ok(ConfigLock(path))
    }
    /// Lives inside the config dir, which every jailed claude may read.
    pub fn empty_mcp(&self) -> PathBuf {
        self.clean_config_dir().join("empty-mcp.json")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for d in [
            &self.work,
            &self.clones_dir(),
            &self.jails_dir(),
            &self.runs_dir(),
            &self.scores_dir(),
            &self.clean_config_dir(),
            &self.work.join("baselines"),
            &self.work.join("tmp"),
        ] {
            std::fs::create_dir_all(d).with_context(|| format!("creating {}", d.display()))?;
        }
        Ok(())
    }

    /// Settings for the clean config dir: no hooks (plugins' included), no
    /// auto-memory, no project MCP servers. Rewritten before every run.
    pub fn ensure_clean_config(&self) -> Result<()> {
        self.ensure_dirs()?;
        std::fs::write(self.empty_mcp(), "{\"mcpServers\":{}}\n")?;
        let settings = serde_json::json!({
            "hooks": {},
            "disableAllHooks": true,
            "autoMemoryEnabled": false,
            "includeCoAuthoredBy": false,
            "enableAllProjectMcpServers": false,
            "cleanupPeriodDays": 1,
        });
        std::fs::write(
            self.clean_config_dir().join("settings.json"),
            serde_json::to_string_pretty(&settings)? + "\n",
        )?;
        Ok(())
    }

    /// Remove everything a previous run left in the config dir that a later
    /// run could read or load: transcripts, memory, todos, shell snapshots,
    /// user-level CLAUDE.md, skills, agents, commands, and the per-project
    /// history in `.claude.json`. Authentication and settings stay.
    pub fn reset_config_state(&self) -> Result<()> {
        let dir = self.clean_config_dir();
        for name in [
            "projects", "sessions", "session-env", "shell-snapshots", "todos",
            "file-history", "backups", "skills", "agents", "commands",
            "output-styles", "plans", "CLAUDE.md",
        ] {
            let p = dir.join(name);
            if p.is_dir() {
                std::fs::remove_dir_all(&p).with_context(|| format!("clearing {}", p.display()))?;
            } else if p.exists() {
                std::fs::remove_file(&p).with_context(|| format!("clearing {}", p.display()))?;
            }
        }
        let cj = dir.join(".claude.json");
        if cj.exists() {
            let text = std::fs::read_to_string(&cj)?;
            if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(o) = v.as_object_mut() {
                    o.insert("projects".into(), serde_json::json!({}));
                }
                std::fs::write(&cj, serde_json::to_string_pretty(&v)?)?;
            }
        }
        Ok(())
    }

    /// Paths the agent may neither read nor write (before the re-allows):
    /// your home, /tmp (other Claude sessions keep scratch there), the
    /// per-user temp folders, the work dir, the experiment root, the source
    /// tree, and anything configured.
    pub fn denies_for(&self, arm: &Arm) -> Result<Vec<PathBuf>> {
        let mut v = self.base_denies()?;
        for d in &arm.deny_extra {
            let p = expand(d);
            if !p.is_absolute() {
                bail!("deny_extra path '{d}' must be absolute (or start with ~/)");
            }
            v.push(p);
        }
        Ok(v)
    }

    /// The always-on denies plus `isolation.deny`, for any jailed process.
    pub fn base_denies(&self) -> Result<Vec<PathBuf>> {
        let mut v = Vec::new();
        v.push(home()?);
        v.push(PathBuf::from("/private/tmp"));
        if let Some(user_folders) = user_temp_root() {
            v.push(user_folders);
        }
        v.push(self.work.clone());
        v.push(self.root.clone());
        v.push(self.resolve(&self.cfg.target.source));
        for d in &self.cfg.isolation.deny {
            let p = expand(d);
            if !p.is_absolute() {
                bail!("isolation deny path '{d}' must be absolute (or start with ~/)");
            }
            v.push(p);
        }
        Ok(v)
    }

    /// Read-only re-allows: the claude binary, configured toolchains, PATH dirs.
    pub fn read_allows(&self) -> Result<Vec<PathBuf>> {
        let mut v = vec![claude_binary()?];
        if uses_keychain() {
            v.push(home()?.join("Library/Keychains"));
        }
        for d in &self.bin_dirs {
            v.push(d.parent().unwrap_or(d).to_path_buf());
        }
        for d in self.cfg.isolation.allow_read.iter().chain(&self.cfg.isolation.path) {
            let p = expand(d);
            if !p.is_absolute() {
                bail!("isolation path '{d}' must be absolute (or start with ~/)");
            }
            v.push(p);
        }
        Ok(v)
    }

    /// The agent's PATH: configured dirs first, then the system dirs.
    pub fn agent_path(&self) -> String {
        let mut parts: Vec<String> = self
            .bin_dirs
            .iter()
            .map(|d| d.to_string_lossy().to_string())
            .chain(self.cfg.isolation.path.iter().map(|d| expand(d).to_string_lossy().to_string()))
            .collect();
        for d in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
            parts.push(d.into());
        }
        parts.join(":")
    }

    /// Give a scratch HOME what keychain auth needs: a `Library/Keychains`
    /// symlink to the real one (Claude Code reads its token with the
    /// `security` tool, which looks under $HOME). No-op with env credentials.
    pub fn prepare_home(&self, home_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(home_dir)?;
        if uses_keychain() {
            std::fs::create_dir_all(home_dir.join("Library"))?;
            std::os::unix::fs::symlink(home()?.join("Library/Keychains"), home_dir.join("Library/Keychains"))
                .context("linking the keychain into the run's HOME")?;
        }
        Ok(())
    }

    /// The agent's whole environment. Nothing is inherited except the
    /// credential variables and the names listed in `isolation.env`: no SSH
    /// agent socket, no other tokens, no Claude Code session or messaging
    /// sockets.
    pub fn agent_env(&self, home_dir: &Path, tmp_dir: &Path) -> Vec<(String, String)> {
        let mut env = vec![
            ("PATH".to_string(), self.agent_path()),
            ("HOME".to_string(), home_dir.to_string_lossy().to_string()),
            ("TMPDIR".to_string(), format!("{}/", tmp_dir.to_string_lossy())),
            ("LANG".to_string(), "en_US.UTF-8".to_string()),
            ("SHELL".to_string(), "/bin/bash".to_string()),
            ("TERM".to_string(), "dumb".to_string()),
            ("CLAUDE_CONFIG_DIR".to_string(), self.clean_config_dir().to_string_lossy().to_string()),
            ("CLAUDE_CODE_DISABLE_AUTO_MEMORY".to_string(), "1".to_string()),
            // Keep Claude Code's own scratch out of /tmp (where every other
            // session's scratch lives) and inside the run's allowed dir.
            ("CLAUDE_CODE_TMPDIR".to_string(), tmp_dir.to_string_lossy().to_string()),
            ("DISABLE_AUTOUPDATER".to_string(), "1".to_string()),
        ];
        for k in ["USER", "LOGNAME"] {
            if let Ok(v) = std::env::var(k) {
                env.push((k.to_string(), v));
            }
        }
        for k in CREDENTIAL_VARS.iter().copied().chain(self.cfg.isolation.env.iter().map(|s| s.as_str())) {
            if let Ok(v) = std::env::var(k) {
                env.push((k.to_string(), v));
            }
        }
        env
    }

    pub fn require_arm(&self, id: &str) -> Result<&Arm> {
        self.cfg
            .arm(id)
            .ok_or_else(|| anyhow!("no arm named '{id}' in experiment.toml"))
    }
}

/// Run each resolve command and return the directory of the binary it prints.
fn resolve_bins(cmds: &[String]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for c in cmds {
        let o = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(c)
            .output()
            .with_context(|| format!("running isolation.resolve command `{c}`"))?;
        let printed = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !o.status.success() || printed.is_empty() {
            bail!("isolation.resolve `{c}` failed: {}", String::from_utf8_lossy(&o.stderr).trim());
        }
        let bin = PathBuf::from(&printed)
            .canonicalize()
            .with_context(|| format!("isolation.resolve `{c}` printed '{printed}', which does not exist"))?;
        out.push(bin.parent().context("resolved binary has no parent dir")?.to_path_buf());
    }
    Ok(out)
}

pub struct ConfigLock(PathBuf);

impl Drop for ConfigLock {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

/// Credentials passed to the agent when set. With either one present the
/// keychain stays closed to the jail.
pub const CREDENTIAL_VARS: &[&str] = &["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"];

/// Without an env credential, claude authenticates from the macOS keychain,
/// and the jail has to let it (and therefore the agent) read keychain items.
pub fn uses_keychain() -> bool {
    CREDENTIAL_VARS.iter().all(|k| std::env::var(k).map(|v| v.is_empty()).unwrap_or(true))
}

pub fn stem_name(arm: &str, task: &str, rep: u32) -> String {
    if task.is_empty() {
        format!("{arm}__r{rep}")
    } else {
        format!("{arm}__{task}__r{rep}")
    }
}

pub fn home() -> Result<PathBuf> {
    std::env::var("HOME")
        .map(PathBuf::from)
        .map_err(|_| anyhow!("HOME is not set"))
}

/// macOS keeps per-user temp and cache folders under
/// /private/var/folders/xx/<id>/{T,C,0}; deny the whole <id> folder.
fn user_temp_root() -> Option<PathBuf> {
    let t = std::env::temp_dir().canonicalize().ok()?;
    if t.starts_with("/private/var/folders") {
        t.parent().map(|p| p.to_path_buf())
    } else {
        Some(t)
    }
}

/// The real claude binary (symlinks followed), so the jail can re-allow it.
pub fn claude_binary() -> Result<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':').filter(|d| !d.is_empty()) {
        let p = Path::new(dir).join("claude");
        if p.is_file() {
            return p.canonicalize().context("resolving the claude binary");
        }
    }
    bail!("`claude` not found on PATH")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_do_not_collide() {
        assert_ne!(stem_name("a-b", "c", 1), stem_name("a", "b-c", 1));
        assert_eq!(stem_name("cold", "", 2), "cold__r2");
        assert_eq!(stem_name("i0", "t1", 3), "i0__t1__r3");
    }
}

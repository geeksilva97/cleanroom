//! Build a clean, source-only clone for an arm, apply context and overlays,
//! and record a baseline the run's changes are diffed against.

use crate::config::{Arm, ContextMode, Method};
use crate::workspace::Workspace;
use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;

/// Rebuild the arm's clone from scratch. `baseline` (task experiments)
/// commits the starting tree into a git dir kept OUTSIDE the clone.
pub fn build(ws: &Workspace, arm: &Arm, baseline: bool) -> Result<()> {
    ws.ensure_dirs()?;
    let root = ws.clone_root(&arm.id);
    if root.exists() {
        // Never reuse a tree a previous run touched: fail loudly instead.
        std::fs::remove_dir_all(&root)
            .with_context(|| format!("removing previous clone {} (check its permissions/flags)", root.display()))?;
    }
    std::fs::create_dir_all(&root)?;
    let dst = ws.clone_app(&arm.id);
    let src = ws.resolve(&ws.cfg.target.source);

    match ws.cfg.target.method {
        Method::GitArchive => git_archive(&src, &dst)?,
        Method::Copy => {
            copy_tree(&src, &dst)?;
            strip_local_state(&dst)?;
        }
    }

    if arm.context == ContextMode::OnDisk {
        let file = arm
            .context_file
            .as_ref()
            .context("arm.context = on-disk but no context_file")?;
        let dest_rel = match &arm.context_dest {
            Some(d) => d.clone(),
            None => format!(
                "docs/{}",
                file.file_name()
                    .context("context_file has no file name")?
                    .to_string_lossy()
            ),
        };
        let dest = dst.join(&dest_rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(ws.resolve(file), &dest)
            .with_context(|| format!("placing on-disk context at {dest_rel}"))?;
    }

    if let Some(dir) = &arm.overlay {
        let src_dir = ws.resolve(dir);
        if !src_dir.is_dir() {
            bail!("arm '{}' overlay {} is not a directory", arm.id, src_dir.display());
        }
        let status = Command::new("cp")
            .arg("-R")
            .arg(format!("{}/.", src_dir.display()))
            .arg(&dst)
            .status()
            .context("cp -R overlay")?;
        if !status.success() {
            bail!("copying overlay for arm '{}' failed", arm.id);
        }
    }

    if arm.git_diff {
        wrap_git_diff(&dst)?;
    } else if baseline {
        let gd = ws.baseline_git(&arm.id);
        if gd.exists() {
            std::fs::remove_dir_all(&gd)?;
        }
        harness_git(&gd, &dst, &["init", "-q", "-b", "main"])?;
        harness_git(&gd, &dst, &["add", "-A"])?;
        harness_git(&gd, &dst, &["commit", "-q", "--allow-empty", "-m", "baseline"])?;
    }
    Ok(())
}

/// The run's changes vs the baseline, new and deleted files included.
pub fn diff_vs_baseline(ws: &Workspace, arm: &Arm) -> Result<String> {
    let gd = ws.baseline_git(&arm.id);
    let wt = ws.clone_app(&arm.id);
    harness_git(&gd, &wt, &["add", "-A"])?;
    harness_git(&gd, &wt, &["diff", "--cached", "--no-ext-diff", "--no-textconv", "HEAD"])
}

/// git for the harness itself: an explicit git dir outside the clone, no
/// system or global config, no fsmonitor, no hooks. Nothing the agent wrote
/// can change what these commands execute.
fn harness_git(git_dir: &Path, work_tree: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg(format!("--git-dir={}", git_dir.display()))
        .arg(format!("--work-tree={}", work_tree.display()))
        .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"])
        .args(["-c", "user.email=cleanroom@example.com", "-c", "user.name=cleanroom"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(work_tree)
        .output()
        .with_context(|| format!("git {:?}", args))?;
    if !out.status.success() {
        bail!("git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn git_archive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    let mut archive = Command::new("git")
        .args(["archive", "HEAD"])
        .current_dir(src)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .context("git archive (is the source a git repo?)")?;
    let status = Command::new("tar")
        .args(["-x", "-C"])
        .arg(dst)
        .stdin(archive.stdout.take().context("git archive stdout")?)
        .status()
        .context("extracting git archive")?;
    if !archive.wait()?.success() || !status.success() {
        bail!("git archive | tar failed for {}", src.display());
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    let status = Command::new("cp")
        .arg("-R")
        .arg(src)
        .arg(dst)
        .status()
        .context("cp -R source clone")?;
    if !status.success() {
        bail!("cp -R failed");
    }
    Ok(())
}

/// `copy` brings untracked files along; drop the ones that carry history,
/// local agent configuration or secrets.
fn strip_local_state(dir: &Path) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let ft = entry.file_type()?;
        let drop = name == ".git" || name == ".claude" || name == "CLAUDE.local.md" || name.starts_with(".env");
        if drop {
            if ft.is_dir() {
                std::fs::remove_dir_all(&path)?;
            } else {
                std::fs::remove_file(&path)?;
            }
        } else if ft.is_dir() {
            strip_local_state(&path)?;
        }
    }
    Ok(())
}

/// Present the whole app as a branch diff vs an empty baseline, with a local
/// `origin/HEAD` ref (no remote) so `git diff origin/HEAD...` shows everything.
fn wrap_git_diff(dst: &Path) -> Result<()> {
    let git = |args: &[&str]| -> Result<String> {
        let out = Command::new("git")
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(dst)
            .output()
            .with_context(|| format!("git {:?}", args))?;
        if !out.status.success() {
            bail!("git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    if dst.join(".git").exists() {
        std::fs::remove_dir_all(dst.join(".git"))?;
    }
    git(&["init", "-q"])?;
    git(&["config", "user.email", "cleanroom@example.com"])?;
    git(&["config", "user.name", "cleanroom"])?;
    git(&["config", "commit.gpgsign", "false"])?;
    git(&["commit", "-q", "--allow-empty", "-m", "baseline (empty tree)"])?;
    git(&["branch", "-M", "main"])?;
    let base = git(&["rev-parse", "main"])?;
    git(&["checkout", "-q", "-b", "feature"])?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "import app under review"])?;
    git(&["update-ref", "refs/remotes/origin/main", &base])?;
    git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"])?;
    Ok(())
}

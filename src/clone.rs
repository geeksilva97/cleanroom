//! Build a clean, source-only clone for an arm, apply on-disk context, and
//! (optionally) wrap it in a synthetic git repo so diff-based skills see the
//! whole app as a reviewable change.

use crate::config::Arm;
use crate::workspace::Workspace;
use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;

pub fn build(ws: &Workspace, arm: &Arm, baseline: bool) -> Result<()> {
    ws.ensure_dirs()?;
    let dst = ws.clone_app(&arm.id);
    if dst.exists() {
        std::fs::remove_dir_all(&dst).ok();
    }
    std::fs::create_dir_all(ws.clone_root(&arm.id))?;
    let src = ws.resolve(&ws.cfg.target.source);

    match ws.cfg.target.method.as_str() {
        "git-archive" => git_archive(&src, &dst)?,
        "copy" => copy_tree(&src, &dst)?,
        other => bail!("unknown target.method '{other}' (use 'git-archive' or 'copy')"),
    }

    // On-disk context: drop the context file into the clone (e.g. docs/threat-model.md).
    if arm.context == "on-disk" {
        let file = arm
            .context_file
            .as_ref()
            .context("arm.context = on-disk but no context_file")?;
        let dest_rel = arm.context_dest.clone().unwrap_or_else(|| {
            format!("docs/{}", file.file_name().unwrap().to_string_lossy())
        });
        let dest = dst.join(&dest_rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(ws.resolve(file), &dest)
            .with_context(|| format!("placing on-disk context at {dest_rel}"))?;
    }

    // Overlay: copy a directory's contents over the clone root.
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
        git_baseline(&dst)?;
    }
    Ok(())
}

fn git_in(dst: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dst)
        .output()
        .with_context(|| format!("git {:?}", args))?;
    if !out.status.success() {
        bail!("git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Stage every top-level entry explicitly (never `git add -A`).
fn stage_all_entries(dst: &Path) -> Result<()> {
    let mut add: Vec<String> = vec!["add".into()];
    for entry in std::fs::read_dir(dst)? {
        let name = entry?.file_name().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        add.push(name);
    }
    let refs: Vec<&str> = add.iter().map(|s| s.as_str()).collect();
    git_in(dst, &refs)?;
    Ok(())
}

/// Commit the clone as it is before the agent starts, so the run's changes
/// can be diffed afterwards. One commit, no remote, no history to probe.
fn git_baseline(dst: &Path) -> Result<()> {
    git_in(dst, &["init", "-q", "-b", "main"])?;
    git_in(dst, &["config", "user.email", "dev@example.com"])?;
    git_in(dst, &["config", "user.name", "dev"])?;
    git_in(dst, &["config", "commit.gpgsign", "false"])?;
    stage_all_entries(dst)?;
    git_in(dst, &["commit", "-q", "-m", "initial"])?;
    Ok(())
}

/// The agent's changes vs the baseline commit, new files included.
pub fn diff_vs_baseline(dst: &Path) -> Result<String> {
    stage_all_entries(dst)?;
    git_in(dst, &["diff", "--cached", "HEAD"])
}

fn git_archive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    // git archive HEAD | tar -x -C dst
    let archive = Command::new("git")
        .args(["archive", "HEAD"])
        .current_dir(src)
        .output()
        .context("git archive (is the source a git repo?)")?;
    if !archive.status.success() {
        bail!(
            "git archive failed: {}",
            String::from_utf8_lossy(&archive.stderr)
        );
    }
    let mut tar = Command::new("tar")
        .args(["-x", "-C"])
        .arg(dst)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .context("spawning tar")?;
    use std::io::Write;
    tar.stdin
        .take()
        .unwrap()
        .write_all(&archive.stdout)
        .context("piping archive to tar")?;
    let status = tar.wait()?;
    if !status.success() {
        bail!("tar extract failed");
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    // cp -R, then strip any .git so no history/branches leak.
    let status = Command::new("cp")
        .arg("-R")
        .arg(src)
        .arg(dst)
        .status()
        .context("cp -R source clone")?;
    if !status.success() {
        bail!("cp -R failed");
    }
    let dotgit = dst.join(".git");
    if dotgit.exists() {
        std::fs::remove_dir_all(&dotgit).ok();
    }
    Ok(())
}

/// Present the whole app as a branch diff vs an empty baseline, with a local
/// `origin/HEAD` ref (no remote) so `git diff origin/HEAD...` shows everything.
fn wrap_git_diff(dst: &Path) -> Result<()> {
    let git = |args: &[&str]| -> Result<String> {
        let out = Command::new("git")
            .args(args)
            .current_dir(dst)
            .output()
            .with_context(|| format!("git {:?}", args))?;
        if !out.status.success() {
            bail!("git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    if dst.join(".git").exists() {
        std::fs::remove_dir_all(dst.join(".git")).ok();
    }
    git(&["init", "-q"])?;
    git(&["config", "user.email", "cleanroom@example.com"])?;
    git(&["config", "user.name", "cleanroom"])?;
    git(&["config", "commit.gpgsign", "false"])?;
    git(&["commit", "-q", "--allow-empty", "-m", "baseline (empty tree)"])?;
    git(&["branch", "-M", "main"])?;
    let base = git(&["rev-parse", "main"])?;
    git(&["checkout", "-q", "-b", "feature"])?;
    // stage explicit top-level entries (never `git add -A`)
    let mut add: Vec<String> = vec!["add".into()];
    for entry in std::fs::read_dir(dst)? {
        let name = entry?.file_name().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        add.push(name);
    }
    let add_refs: Vec<&str> = add.iter().map(|s| s.as_str()).collect();
    git(&add_refs)?;
    git(&["commit", "-q", "-m", "import app under review"])?;
    // manufacture origin/HEAD -> baseline (local ref, no fetchable remote)
    git(&["update-ref", "refs/remotes/origin/main", &base])?;
    git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"])?;
    Ok(())
}

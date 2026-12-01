//! Render `sandbox-exec` (Seatbelt) profiles.
//!
//! Seatbelt applies the last matching rule, so each profile is: allow by
//! default, deny reads AND writes over every private area (home, /tmp, the
//! per-user temp folders, the work dir, the experiment), then re-allow the
//! few paths the process needs. Localhost is unreachable, and the binaries
//! that hand work to processes outside the sandbox (launchctl, open,
//! osascript) cannot be executed.
//!
//! This is a policy for an honest-but-curious agent. Seatbelt is not a VM:
//! a determined agent still has the network and the Mach services that
//! `allow default` leaves open. See the README's threat model.

use crate::config::Arm;
use crate::workspace::Workspace;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const NO_ESCAPE_EXEC: &[&str] = &["/bin/launchctl", "/usr/bin/open", "/usr/bin/osascript"];

/// Profile for the agent of one arm.
pub fn render(ws: &Workspace, arm: &Arm) -> Result<String> {
    let denies = ws.denies_for(arm)?;
    let reads = ws.read_allows()?;
    let read_write = vec![
        ws.clone_root(&arm.id),
        ws.clean_config_dir(),
        ws.run_tmp(&arm.id),
    ];
    let mut s = header();
    rule(&mut s, "deny file-read* file-write*", &denies);
    rule(&mut s, "allow file-read*", &reads);
    rule(&mut s, "allow file-read* file-write*", &read_write);
    s.push_str("(deny network-outbound (remote ip \"localhost:*\"))\n");
    no_escape_exec(&mut s);
    Ok(s)
}

/// Profile for a task's check: reads the clone, the baseline git dir and the
/// experiment (where the check script lives), writes only its scratch dir,
/// and has no network at all. The check imports agent-written code, so it
/// runs no less jailed than the agent did.
pub fn render_check(ws: &Workspace, arm: &Arm) -> Result<String> {
    let denies = ws.denies_for(arm)?;
    let mut reads = ws.read_allows()?;
    reads.push(ws.clone_root(&arm.id));
    reads.push(ws.baseline_git(&arm.id));
    reads.push(ws.root.clone());
    let mut s = header();
    rule(&mut s, "deny file-read* file-write*", &denies);
    rule(&mut s, "allow file-read*", &reads);
    rule(&mut s, "allow file-read* file-write*", &[ws.check_tmp()]);
    s.push_str("(deny network*)\n");
    no_escape_exec(&mut s);
    Ok(s)
}

/// Profile for the scan judge: it needs only its config dir and an empty
/// working dir; everything private is denied and localhost is unreachable.
pub fn render_judge(ws: &Workspace, judge_dir: &Path) -> Result<String> {
    let mut s = header();
    rule(&mut s, "deny file-read* file-write*", &ws.base_denies()?);
    rule(&mut s, "allow file-read*", &ws.read_allows()?);
    rule(&mut s, "allow file-read* file-write*", &[ws.clean_config_dir(), judge_dir.to_path_buf()]);
    s.push_str("(deny network-outbound (remote ip \"localhost:*\"))\n");
    no_escape_exec(&mut s);
    Ok(s)
}

pub fn write(ws: &Workspace, arm: &Arm) -> Result<PathBuf> {
    ws.ensure_dirs()?;
    let path = ws.jail_file(&arm.id);
    std::fs::write(&path, render(ws, arm)?)
        .with_context(|| format!("writing jail {}", path.display()))?;
    Ok(path)
}

pub fn write_check(ws: &Workspace, arm: &Arm) -> Result<PathBuf> {
    ws.ensure_dirs()?;
    let path = ws.jails_dir().join(format!("{}.check.sb", arm.id));
    std::fs::write(&path, render_check(ws, arm)?)
        .with_context(|| format!("writing check jail {}", path.display()))?;
    Ok(path)
}

fn header() -> String {
    "(version 1)\n(allow default)\n".to_string()
}

fn rule(s: &mut String, action: &str, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    // Seatbelt matches resolved paths: on macOS $TMPDIR lives under
    // /var -> /private/var, so an unresolved path silently never matches.
    let resolved: Vec<PathBuf> = paths.iter().map(|p| resolve_through_symlinks(p)).collect();
    s.push_str(&format!("({action}\n"));
    for p in &resolved {
        s.push_str(&format!("  (subpath \"{}\")\n", escape(p)));
    }
    s.push_str(")\n");
    if action.starts_with("allow") {
        // Path resolution (realpath, node's module loader) lstat()s every
        // ancestor. Allow metadata only on those exact directories: no
        // listing, no reading of anything else inside them.
        let mut ancestors: Vec<PathBuf> = resolved
            .iter()
            .flat_map(|p| p.ancestors().skip(1).map(Path::to_path_buf).collect::<Vec<_>>())
            .filter(|a| a.as_os_str().len() > 1)
            .collect();
        ancestors.sort();
        ancestors.dedup();
        if !ancestors.is_empty() {
            s.push_str("(allow file-read-metadata\n");
            for a in &ancestors {
                s.push_str(&format!("  (literal \"{}\")\n", escape(a)));
            }
            s.push_str(")\n");
        }
    }
}

fn no_escape_exec(s: &mut String) {
    s.push_str("(deny process-exec");
    for b in NO_ESCAPE_EXEC {
        s.push_str(&format!(" (literal \"{b}\")"));
    }
    s.push_str(")\n");
}

/// Canonicalize the longest existing ancestor and re-append the rest, so
/// paths that do not exist yet still resolve symlinks.
pub fn resolve_through_symlinks(p: &Path) -> PathBuf {
    let mut existing = p.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match (existing.file_name(), existing.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name.to_os_string());
                existing = parent.to_path_buf();
            }
            _ => return p.to_path_buf(),
        }
    }
    let mut out = existing.canonicalize().unwrap_or(existing);
    for part in rest.iter().rev() {
        out.push(part);
    }
    out
}

fn escape(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quotes_and_backslashes() {
        assert_eq!(escape(Path::new("/a\"b\\c")), "/a\\\"b\\\\c");
    }

    #[test]
    fn resolves_missing_tail_through_symlinked_parent() {
        let tmp = std::env::temp_dir(); // /var/folders/... on macOS
        let p = resolve_through_symlinks(&tmp.join("cleanroom-does-not-exist/x"));
        assert!(p.ends_with("cleanroom-does-not-exist/x"));
        assert_eq!(p.parent().unwrap().parent().unwrap(), tmp.canonicalize().unwrap());
    }
}

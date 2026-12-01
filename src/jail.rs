//! Render a `sandbox-exec` (Seatbelt) profile that denies file reads to a set
//! of paths. `allow default` keeps the agent working; the deny list is the jail.

use crate::config::Arm;
use crate::workspace::Workspace;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn render(ws: &Workspace, arm: &Arm) -> Result<String> {
    let denies = ws.denies_for(arm)?;
    let mut s = String::from("(version 1)\n(allow default)\n(deny file-read*\n");
    for d in denies {
        // Seatbelt matches resolved paths: on macOS $TMPDIR lives under
        // /var -> /private/var, so an unresolved deny silently never matches.
        s.push_str(&format!("  (subpath \"{}\")\n", escape(&resolve_through_symlinks(&d))));
    }
    s.push_str(")\n");
    Ok(s)
}

pub fn write(ws: &Workspace, arm: &Arm) -> Result<PathBuf> {
    ws.ensure_dirs()?;
    let path = ws.jail_file(&arm.id);
    let body = render(ws, arm)?;
    std::fs::write(&path, body).with_context(|| format!("writing jail {}", path.display()))?;
    Ok(path)
}

/// Canonicalize the longest existing ancestor and re-append the rest, so
/// paths that do not exist yet (another arm's clone) still resolve symlinks.
fn resolve_through_symlinks(p: &Path) -> PathBuf {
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

fn escape(p: &PathBuf) -> String {
    p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
}

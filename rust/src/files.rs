use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A directory entry as reported to the web UI.
#[derive(Serialize, Debug, Clone)]
pub struct EntryInfo {
    pub name: String,
    /// Relative path (``/`` separated, no leading slash) of the entry.
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    /// Unix timestamp (seconds) of the last modification.
    pub modified: u64,
}

/// Normalizes a user-supplied relative path: drops empty segments and `.`
/// entries, resolves `..` without ever escaping, and joins the rest with
/// single `/` separators. The root directory is the empty string.
pub fn clean_rel(rel: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in rel.split('/').filter(|s| !s.is_empty()) {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Resolves a *cleaned* relative path under `root`. Callers must pass the
/// output of [`clean_rel`] so the result can never escape `root`.
pub fn resolve(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for part in rel.split('/').filter(|s| !s.is_empty()) {
        out.push(part);
    }
    out
}

/// Lists the directory at `rel` (empty string = root).
/// Entries are sorted directories-first, then case-insensitively by name.
pub fn list_dir(root: &Path, rel: &str) -> Result<Vec<EntryInfo>, String> {
    let rel = clean_rel(rel);
    let full = resolve(root, &rel);
    if !full.exists() {
        return Err(format!("path not found: {rel}"));
    }
    if !full.is_dir() {
        return Err(format!("not a directory: {rel}"));
    }
    let read_dir = std::fs::read_dir(&full).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let meta = item.metadata();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .as_ref()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        entries.push(EntryInfo {
            name,
            path,
            is_dir,
            size,
            modified,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// Creates the directory at `rel` (including missing parents).
pub fn make_dir(root: &Path, rel: &str) -> Result<(), String> {
    let rel = clean_rel(rel);
    if rel.is_empty() {
        return Err("cannot create the root".into());
    }
    let full = resolve(root, &rel);
    if full.exists() {
        return Err(format!("already exists: {rel}"));
    }
    std::fs::create_dir_all(&full).map_err(|e| e.to_string())
}

/// Deletes the file, or the directory at `rel` **recursively** (with its
/// contents). The root itself can never be deleted.
pub fn delete(root: &Path, rel: &str) -> Result<(), String> {
    let rel = clean_rel(rel);
    if rel.is_empty() {
        return Err("cannot delete the root".into());
    }
    let full = resolve(root, &rel);
    if !full.exists() {
        return Err(format!("path not found: {rel}"));
    }
    let result = if full.is_dir() {
        std::fs::remove_dir_all(&full)
    } else {
        std::fs::remove_file(&full)
    };
    result.map_err(|e| e.to_string())
}

/// Renames / moves the entry at `from` to `to` (both relative to `root`).
///
/// The destination must not exist: a raw `fs::rename` would silently
/// overwrite an existing target on the same filesystem, which would be a
/// data-loss bug, so collisions are rejected explicitly.
pub fn rename(root: &Path, from: &str, to: &str) -> Result<(), String> {
    let (from, to) = (clean_rel(from), clean_rel(to));
    if from.is_empty() || to.is_empty() {
        return Err("invalid path".into());
    }
    if from == to {
        return Ok(());
    }
    let dest = resolve(root, &to);
    if dest.exists() {
        return Err(format!("destination already exists: {to}"));
    }
    std::fs::rename(resolve(root, &from), &dest).map_err(|e| e.to_string())
}

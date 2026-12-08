//! Workspace root resolution and canonical `work/` export path confinement.

use std::path::{Component, Path, PathBuf};

/// Locate the workspace root containing `Cargo.toml` or `examples/` from CWD or executable ancestors.
pub fn resolve_workspace_root() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if has_workspace_markers(&cwd) {
            return cwd;
        }
        for anc in cwd.ancestors() {
            if has_workspace_markers(anc) {
                return anc.to_path_buf();
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            if has_workspace_markers(anc) {
                return anc.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn has_workspace_markers(dir: &Path) -> bool {
    dir.join("examples/photonic_qpu_with_cmos_driver/photon_eda.toml").exists()
        || (dir.join("Cargo.toml").exists() && dir.join("crates").is_dir())
}

/// Resolve an input path relative to `root` if a relative path doesn't already exist from CWD.
pub fn resolve_input_path(root: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() || p.exists() {
        p
    } else {
        root.join(raw)
    }
}

/// Normalize a path lexically without hitting the filesystem (rejecting root escapes).
fn lexical_normalize(path: &Path) -> Result<PathBuf, String> {
    let mut stack = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => stack.push(Component::Prefix(p)),
            Component::RootDir => stack.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => {
                match stack.last() {
                    Some(Component::Normal(_)) => {
                        stack.pop();
                    }
                    _ => {
                        return Err("Path traversal ('..') above workspace export sandbox is forbidden".to_string());
                    }
                }
            }
            Component::Normal(s) => stack.push(Component::Normal(s)),
        }
    }
    Ok(stack.iter().collect())
}

/// Confine scripted/CLI artifact exports strictly inside `<root>/work/`.
pub fn sanitize_work_export_path(root: &Path, requested: &str) -> Result<PathBuf, String> {
    let trimmed = requested.trim();
    if trimmed.is_empty() {
        return Err("Export filename cannot be empty".to_string());
    }
    if trimmed.contains('\0') {
        return Err("Export path contains NUL byte".to_string());
    }

    let req_path = Path::new(trimmed);
    if req_path.is_absolute() {
        return Err(format!(
            "Absolute export path '{}' rejected; exports are confined to work/",
            trimmed
        ));
    }

    let work_dir = root.join("work");
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to prepare work directory '{}': {e}", work_dir.display()))?;
    let canonical_work = std::fs::canonicalize(&work_dir)
        .map_err(|e| format!("Failed to canonicalize work directory: {e}"))?;

    // Strip a leading "work/" or "work\" prefix if supplied so both "work/out.vcd" and "out.vcd" work.
    let mut comps = req_path.components().peekable();
    if let Some(Component::Normal(first)) = comps.peek() {
        if *first == std::ffi::OsStr::new("work") {
            comps.next();
        }
    }
    let rel: PathBuf = comps.collect();
    if rel.as_os_str().is_empty() {
        return Err("Export target must name a file inside work/".to_string());
    }
    let clean_rel = lexical_normalize(&rel)?;
    if clean_rel.as_os_str().is_empty() {
        return Err("Export target must name a file inside work/".to_string());
    }

    let candidate = canonical_work.join(&clean_rel);
    if let Some(parent) = candidate.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create export subdirectory: {e}"))?;
        let canonical_parent = std::fs::canonicalize(parent)
            .map_err(|e| format!("Failed to verify export parent directory: {e}"))?;
        if !canonical_parent.starts_with(&canonical_work) {
            return Err("Resolved export directory escapes work/ sandbox".to_string());
        }
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_work_export_confinement_blocks_traversal_and_absolute_paths() {
        let tmp = std::env::temp_dir().join("photon_eda_path_test");
        let _ = std::fs::create_dir_all(&tmp);

        assert!(sanitize_work_export_path(&tmp, "../escape.vcd").is_err());
        assert!(sanitize_work_export_path(&tmp, "work/../../escape.vcd").is_err());
        assert!(sanitize_work_export_path(&tmp, "subdir/../../escape.vcd").is_err());
        assert!(sanitize_work_export_path(&tmp, "").is_err());

        #[cfg(windows)]
        assert!(sanitize_work_export_path(&tmp, "C:\\Windows\\Temp\\bad.vcd").is_err());

        let ok_prefixed = sanitize_work_export_path(&tmp, "work/sub/sim_out.vcd").expect("allowed");
        let canonical_work = std::fs::canonicalize(tmp.join("work")).unwrap();
        assert!(ok_prefixed.starts_with(&canonical_work));

        let ok_bare = sanitize_work_export_path(&tmp, "waveform.vcd").expect("allowed");
        assert!(ok_bare.starts_with(&canonical_work));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

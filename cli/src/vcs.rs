use crate::hash;
use crate::model::Target;
use crate::project::{build_globset, has_skipped_dir};
use ignore::WalkBuilder;
use serde::Serialize;
use similar::TextDiff;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

const MAX_HISTORY_COMMITS: usize = 200;

#[derive(Debug, Clone, Serialize)]
pub struct CodeDrift {
    pub file: String,
    pub code_file: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub enum DiffOutcome {
    Diff { rev: String, unified: String },
    Unavailable(String),
}

/// Advisory VCS code-drift check: find files matching `code_globs` that changed more recently
/// than `spec_path.md` (either via a newer commit or working-tree edits when the spec is clean).
/// Returns `Ok(entries)` when inside git/jj, or `Err(reason)` outside VCS.
pub fn code_drift_for_spec(
    project_root: &Path,
    spec_path: &str,
    code_globs: &[String],
) -> Result<Vec<CodeDrift>, String> {
    if code_globs.is_empty() {
        return Ok(Vec::new());
    }
    let globset = build_globset(code_globs).map_err(|e| e.to_string())?;
    let spec_file = format!("{spec_path}.md");

    let in_git = Command::new("git")
        .current_dir(project_root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|o| o.status.success());

    if !in_git {
        return Err("not inside a git repository".into());
    }

    let spec_ts = git_last_commit_ts(project_root, &spec_file);
    let dirty_files = git_dirty_files(project_root);
    let spec_dirty = dirty_files.contains(&spec_file);

    // Collect matching files under project_root.
    let mut matched = Vec::new();
    let mut walker = WalkBuilder::new(project_root);
    walker.standard_filters(true);
    walker.hidden(false);
    for entry in walker.build().flatten() {
        let p = entry.path();
        if p.is_dir() {
            continue;
        }
        let Ok(rel) = p.strip_prefix(project_root) else {
            continue;
        };
        if has_skipped_dir(rel) {
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if globset.is_match(&rel_str) {
            matched.push(rel_str);
        }
    }
    matched.sort();

    let mut drift = Vec::new();
    for code_file in matched {
        if dirty_files.contains(&code_file) && !spec_dirty {
            drift.push(CodeDrift {
                file: spec_path.to_string(),
                code_file,
                reason: "modified in working tree while spec is unchanged".into(),
            });
            continue;
        }
        if let (Some(s_ts), Some(c_ts)) = (spec_ts, git_last_commit_ts(project_root, &code_file)) {
            if c_ts > s_ts {
                drift.push(CodeDrift {
                    file: spec_path.to_string(),
                    code_file,
                    reason: "committed more recently than spec".into(),
                });
            }
        }
    }

    Ok(drift)
}

fn git_last_commit_ts(root: &Path, rel_file: &str) -> Option<i64> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["log", "-1", "--format=%ct", "--", rel_file])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

fn git_dirty_files(root: &Path) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(out) = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain"])
        .output()
    else {
        return set;
    };
    if !out.status.success() {
        return set;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if line.len() >= 4 {
            let path = line[3..].trim().trim_matches('"');
            if let Some((_, renamed)) = path.split_once(" -> ") {
                set.insert(renamed.trim().replace('\\', "/"));
            } else {
                set.insert(path.replace('\\', "/"));
            }
        }
    }
    set
}

/// Resolve `seen` hash in git or jj history for `target` and produce a unified diff against `current_text`.
pub fn diff_since_seen(
    project_root: &Path,
    target: &Target,
    seen: Option<&str>,
    current_text: &str,
) -> DiffOutcome {
    let Some(seen_hash) = seen else {
        return DiffOutcome::Unavailable("no seen hash recorded".into());
    };
    let rel_file = format!("{}.md", target.path);

    if let Some((rev, old_text)) = find_in_git(project_root, &rel_file, target, seen_hash) {
        return DiffOutcome::Diff {
            rev,
            unified: format_unified_diff(&target.display(), &old_text, current_text),
        };
    }

    if let Some((rev, old_text)) = find_in_jj(project_root, &rel_file, target, seen_hash) {
        return DiffOutcome::Diff {
            rev,
            unified: format_unified_diff(&target.display(), &old_text, current_text),
        };
    }

    DiffOutcome::Unavailable(format!(
        "seen hash {seen_hash} not found in VCS history (outside git/jj or squashed)"
    ))
}

fn find_in_git(
    root: &Path,
    rel_file: &str,
    target: &Target,
    seen_hash: &str,
) -> Option<(String, String)> {
    let log = Command::new("git")
        .current_dir(root)
        .args([
            "log",
            "--format=%H",
            "-n",
            &MAX_HISTORY_COMMITS.to_string(),
            "--",
            rel_file,
        ])
        .output()
        .ok()?;
    if !log.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&log.stdout);
    for sha in stdout.lines().filter(|l| !l.trim().is_empty()) {
        let spec = format!("{sha}:{rel_file}");
        let show = Command::new("git")
            .current_dir(root)
            .args(["show", &spec])
            .output()
            .ok()?;
        if !show.status.success() {
            continue;
        }
        let Ok(raw) = String::from_utf8(show.stdout) else {
            continue;
        };
        if let Some(extracted) = extract_from_raw(&raw, target) {
            if hash::content_hash(&extracted) == seen_hash {
                let short = sha.chars().take(12).collect();
                return Some((short, extracted));
            }
        }
    }
    None
}

fn find_in_jj(
    root: &Path,
    rel_file: &str,
    target: &Target,
    seen_hash: &str,
) -> Option<(String, String)> {
    let log = Command::new("jj")
        .current_dir(root)
        .args([
            "log",
            "--no-graph",
            "-r",
            "::@",
            "-n",
            &MAX_HISTORY_COMMITS.to_string(),
            "-T",
            "commit_id ++ \"\\n\"",
            rel_file,
        ])
        .output()
        .ok()?;
    if !log.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&log.stdout);
    for rev in stdout.lines().filter(|l| !l.trim().is_empty()) {
        let show = Command::new("jj")
            .current_dir(root)
            .args(["file", "show", "-r", rev, rel_file])
            .output()
            .ok()?;
        if !show.status.success() {
            continue;
        }
        let Ok(raw) = String::from_utf8(show.stdout) else {
            continue;
        };
        if let Some(extracted) = extract_from_raw(&raw, target) {
            if hash::content_hash(&extracted) == seen_hash {
                let short = rev.chars().take(12).collect();
                return Some((short, extracted));
            }
        }
    }
    None
}

fn extract_from_raw(raw: &str, target: &Target) -> Option<String> {
    let split = hash::split_frontmatter(raw);
    match &target.section {
        None => Some(split.body),
        Some(sec) => hash::extract(&split.body, sec),
    }
}

fn format_unified_diff(label: &str, old_text: &str, new_text: &str) -> String {
    let old_norm = hash::lf(old_text);
    let new_norm = hash::lf(new_text);
    TextDiff::from_lines(&old_norm, &new_norm)
        .unified_diff()
        .context_radius(3)
        .header(&format!("seen/{label}"), &format!("now/{label}"))
        .to_string()
}

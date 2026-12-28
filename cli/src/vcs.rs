use crate::hash;
use crate::model::Target;
use similar::TextDiff;
use std::path::Path;
use std::process::Command;

const MAX_HISTORY_COMMITS: usize = 200;

#[derive(Debug, Clone)]
pub enum DiffOutcome {
    Diff { rev: String, unified: String },
    Unavailable(String),
}

/// Resolve `seen` hash in git or jj history for `target` and produce a unified diff against `current_text`.
pub fn diff_since_seen(
    project_root: &Path,
    disk_path: &Path,
    target: &Target,
    is_markdown: bool,
    seen: Option<&str>,
    current_text: &str,
) -> DiffOutcome {
    let Some(seen_hash) = seen else {
        return DiffOutcome::Unavailable("no seen hash recorded".into());
    };
    let rel_file = disk_path
        .strip_prefix(project_root)
        .unwrap_or(disk_path)
        .to_string_lossy()
        .replace('\\', "/");

    if let Some((rev, old_text)) =
        find_in_git(project_root, &rel_file, target, is_markdown, seen_hash)
    {
        return DiffOutcome::Diff {
            rev,
            unified: format_unified_diff(&target.display(), &old_text, current_text),
        };
    }

    if let Some((rev, old_text)) =
        find_in_jj(project_root, &rel_file, target, is_markdown, seen_hash)
    {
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
    is_markdown: bool,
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
        if let Some(extracted) = extract_from_raw(&raw, target, is_markdown)
            && hash::content_hash(&extracted) == seen_hash
        {
            let short = sha.chars().take(12).collect();
            return Some((short, extracted));
        }
    }
    None
}

fn find_in_jj(
    root: &Path,
    rel_file: &str,
    target: &Target,
    is_markdown: bool,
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
        if let Some(extracted) = extract_from_raw(&raw, target, is_markdown)
            && hash::content_hash(&extracted) == seen_hash
        {
            let short = rev.chars().take(12).collect();
            return Some((short, extracted));
        }
    }
    None
}

fn extract_from_raw(raw: &str, target: &Target, is_markdown: bool) -> Option<String> {
    let body = if is_markdown {
        hash::split_frontmatter(raw).body
    } else {
        hash::lf(raw)
    };
    match &target.section {
        None => Some(body),
        Some(sec) => hash::extract(&body, sec, is_markdown),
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

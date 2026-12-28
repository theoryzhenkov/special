use crate::config::normalize_path;
use crate::error::CliError;
use crate::graph::Graph;
use crate::hash::INLINE_LINK_RE;
use crate::model::{NodeKind, Target};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tempfile::NamedTempFile;

static SHORTHAND_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r##"^(\s*-\s+)(['"]?)([^'"#@\s]+(?:#[^'"@\s]+)?)(?:@([0-9a-fA-F]*))?(['"]?)(\s*(?:#.*)?)$"##,
    )
    .expect("valid shorthand line regex")
});

static KEY_VAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r##"^(\s*(?:-\s+)?)([A-Za-z_][A-Za-z0-9_-]*):(\s*)(['"]?)([^'"#\r\n]*?)(['"]?)(\s*(?:#.*)?)$"##,
    )
    .expect("valid key-value regex")
});

#[derive(Debug, Clone, Serialize)]
pub struct ReviewChange {
    pub file: String,
    pub line: usize,
    pub target: String,
    pub old_seen: Option<String>,
    pub new_seen: String,
}

#[derive(Debug)]
struct PlannedWrite {
    disk_path: PathBuf,
    new_content: String,
    changes: Vec<ReviewChange>,
}

/// Plan and atomically apply `review` edits across `file_paths`.
/// Writes nothing if any link that would be updated points to a missing/ambiguous target.
pub fn run_review(
    graph: &mut Graph,
    file_paths: &[String],
    only_targets: &[Target],
) -> Result<Vec<ReviewChange>, CliError> {
    let only_set: HashSet<Target> = only_targets.iter().cloned().collect();
    let mut plans: Vec<PlannedWrite> = Vec::new();
    let mut seen_files: HashSet<PathBuf> = HashSet::new();

    for raw_path in file_paths {
        let norm = normalize_path(raw_path);
        let disk_path = graph
            .disk_path_for(&norm)
            .ok_or_else(|| CliError::MissingTarget(format!("file not found: {norm}")))?;
        if !seen_files.insert(disk_path.clone()) {
            continue;
        }
        let is_doc = graph
            .nodes
            .get(&norm)
            .map(|n| n.kind == NodeKind::Doc)
            .unwrap_or_else(|| disk_path.extension().and_then(|e| e.to_str()) == Some("md"));

        let raw = fs::read_to_string(&disk_path)
            .map_err(|e| CliError::Io(format!("failed to read {}: {e}", disk_path.display())))?;

        let (new_content, changes) = plan_file_edit(graph, &norm, is_doc, &raw, &only_set)?;
        if !changes.is_empty() {
            plans.push(PlannedWrite {
                disk_path,
                new_content,
                changes,
            });
        }
    }

    // All targets resolved cleanly -> commit writes atomically via temp file + rename.
    let mut all_changes = Vec::new();
    for plan in plans {
        atomic_write(&plan.disk_path, &plan.new_content)?;
        all_changes.extend(plan.changes);
    }
    Ok(all_changes)
}

fn atomic_write(path: &Path, content: &str) -> Result<(), CliError> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let parent = target
        .parent()
        .ok_or_else(|| CliError::Io(format!("no parent directory for {}", target.display())))?;
    let perms = fs::metadata(&target).ok().map(|m| m.permissions());
    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| {
        CliError::Io(format!(
            "failed to create temp file near {}: {e}",
            target.display()
        ))
    })?;
    tmp.write_all(content.as_bytes())
        .and_then(|_| tmp.flush())
        .map_err(|e| CliError::Io(format!("failed to write temp file: {e}")))?;
    if let Some(p) = perms {
        let _ = fs::set_permissions(tmp.path(), p);
    }
    tmp.persist(&target).map_err(|e| {
        CliError::Io(format!(
            "failed to replace {}: {}",
            target.display(),
            e.error
        ))
    })?;
    Ok(())
}

/// Split raw string into `(line_without_eol, eol)` preserving exact CRLF / LF / EOF bytes.
fn split_lines_preserving_eol(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                out.push((raw[start..i].to_string(), "\r\n".to_string()));
                i += 2;
                start = i;
                continue;
            }
            out.push((raw[start..i].to_string(), "\r".to_string()));
            i += 1;
            start = i;
            continue;
        } else if bytes[i] == b'\n' {
            out.push((raw[start..i].to_string(), "\n".to_string()));
            i += 1;
            start = i;
            continue;
        }
        i += 1;
    }
    if start < bytes.len() {
        out.push((raw[start..].to_string(), String::new()));
    }
    out
}

fn plan_file_edit(
    graph: &mut Graph,
    node_path: &str,
    is_doc: bool,
    raw: &str,
    only_set: &HashSet<Target>,
) -> Result<(String, Vec<ReviewChange>), CliError> {
    let mut lines = split_lines_preserving_eol(raw);
    let mut changes = Vec::new();
    let mut insertions: Vec<(usize, (String, String))> = Vec::new();
    let mut body_start_idx = 0usize;

    // 1. Markdown frontmatter link fields.
    if is_doc
        && !lines.is_empty()
        && lines[0].0 == "---"
        && let Some(fm_end) = lines
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(idx, (l, _))| if l == "---" { Some(idx) } else { None })
    {
        body_start_idx = fm_end + 1;
        let default_eol = lines[0].1.clone();
        let link_defs: HashMap<String, bool> = graph
            .config
            .links
            .iter()
            .map(|(k, v)| (k.clone(), v.seen))
            .collect();

        plan_frontmatter_edits(
            graph,
            node_path,
            &mut lines,
            fm_end,
            &default_eol,
            &link_defs,
            only_set,
            &mut insertions,
            &mut changes,
        )?;
    }

    // 2. Inline `@special:` tracked links (in code files, or HTML comments in Markdown body).
    plan_inline_edits(
        graph,
        node_path,
        is_doc,
        &mut lines,
        body_start_idx,
        only_set,
        &mut changes,
    )?;

    // Apply frontmatter insertions from bottom to top so indices remain valid.
    insertions.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (after_idx, new_line) in insertions {
        lines.insert(after_idx + 1, new_line);
    }

    let mut reconstructed = String::with_capacity(raw.len() + changes.len() * 16);
    for (line, eol) in lines {
        reconstructed.push_str(&line);
        reconstructed.push_str(&eol);
    }
    Ok((reconstructed, changes))
}

#[allow(clippy::too_many_arguments)]
fn plan_frontmatter_edits(
    graph: &mut Graph,
    node_path: &str,
    lines: &mut [(String, String)],
    fm_end: usize,
    default_eol: &str,
    link_defs: &HashMap<String, bool>,
    only_set: &HashSet<Target>,
    insertions: &mut Vec<(usize, (String, String))>,
    changes: &mut Vec<ReviewChange>,
) -> Result<(), CliError> {
    let mut i = 1;
    while i < fm_end {
        let line_text = &lines[i].0;
        // Look for top-level configured link key.
        let matched_key = link_defs.iter().find_map(|(k, &seen_default)| {
            if let Some(rest) = line_text.strip_prefix(k.as_str())
                && rest.starts_with(':')
            {
                Some((k.as_str(), seen_default))
            } else {
                None
            }
        });

        let Some((_key_name, seen_default)) = matched_key else {
            i += 1;
            continue;
        };

        // Find the range of lines belonging to this YAML sequence.
        let list_start = i + 1;
        let mut list_end = list_start;
        while list_end < fm_end {
            let l = &lines[list_end].0;
            if !l.is_empty() && !l.starts_with(' ') && !l.starts_with('\t') && !l.starts_with('#') {
                break;
            }
            list_end += 1;
        }

        // Partition into individual `- ...` items.
        let mut items: Vec<(usize, usize)> = Vec::new();
        let mut cur = list_start;
        while cur < list_end {
            let trimmed = lines[cur].0.trim_start();
            if trimmed.starts_with("- ") || trimmed == "-" {
                let item_start = cur;
                cur += 1;
                while cur < list_end {
                    let t = lines[cur].0.trim_start();
                    if t.starts_with("- ") || t == "-" {
                        break;
                    }
                    cur += 1;
                }
                items.push((item_start, cur));
            } else {
                cur += 1;
            }
        }

        for (start, end) in items {
            let first_line = lines[start].0.clone();
            let trimmed_after_dash = first_line
                .trim_start()
                .strip_prefix('-')
                .unwrap_or("")
                .trim_start();
            let is_mapping = end > start + 1
                || trimmed_after_dash.starts_with("path:")
                || trimmed_after_dash.starts_with("section:")
                || trimmed_after_dash.starts_with("local:")
                || trimmed_after_dash.starts_with("seen:");

            if !is_mapping {
                let Some(caps) = SHORTHAND_LINE_RE.captures(&first_line) else {
                    continue;
                };
                let prefix = &caps[1];
                let open_q = &caps[2];
                let raw_target = &caps[3];
                let has_at = first_line.contains('@');
                let old_seen = caps
                    .get(4)
                    .map(|m| m.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_lowercase());
                let close_q = &caps[5];
                let trailing = &caps[6];

                // Only update if field has `seen = true` OR the entry already uses `@`.
                if !seen_default && !has_at {
                    continue;
                }

                let Ok(target) = Target::parse(raw_target) else {
                    continue;
                };
                if !matches_only(&target, only_set) {
                    continue;
                }
                let resolved = graph.resolve_target(&target).ok_or_else(|| {
                    CliError::MissingTarget(format!(
                        "{node_path}: missing or ambiguous link target `{}`",
                        target.display()
                    ))
                })?;

                if old_seen.as_deref() == Some(resolved.hash.as_str()) {
                    continue;
                }

                lines[start].0 = format!(
                    "{prefix}{open_q}{raw_target}@{}{close_q}{trailing}",
                    resolved.hash
                );
                changes.push(ReviewChange {
                    file: node_path.to_string(),
                    line: start + 1,
                    target: target.display(),
                    old_seen,
                    new_seen: resolved.hash,
                });
            } else {
                let mut path_val: Option<String> = None;
                let mut sec_val: Option<String> = None;
                let mut seen_line: Option<usize> = None;
                let mut old_seen: Option<String> = None;
                let mut last_kv_line = start;
                let mut field_indent = {
                    let base_indent = first_line.len() - first_line.trim_start().len();
                    " ".repeat(base_indent + 2)
                };

                for (idx, (l, _)) in lines.iter().enumerate().take(end).skip(start) {
                    if let Some(caps) = KEY_VAL_RE.captures(l) {
                        let key = &caps[2];
                        let val = caps[5].trim();
                        last_kv_line = idx;
                        if idx > start {
                            let ind = l.len() - l.trim_start().len();
                            field_indent = " ".repeat(ind);
                        }
                        match key {
                            "path" => path_val = Some(normalize_path(val)),
                            "section" if !val.is_empty() => sec_val = Some(val.to_string()),
                            "seen" => {
                                seen_line = Some(idx);
                                if !val.is_empty() {
                                    old_seen = Some(val.to_lowercase());
                                }
                            }
                            _ => {}
                        }
                    }
                }

                if !seen_default && seen_line.is_none() {
                    continue;
                }
                let Some(tpath) = path_val else {
                    continue;
                };
                let target = Target {
                    path: tpath,
                    section: sec_val,
                };
                if !matches_only(&target, only_set) {
                    continue;
                }
                let resolved = graph.resolve_target(&target).ok_or_else(|| {
                    CliError::MissingTarget(format!(
                        "{node_path}: missing or ambiguous link target `{}`",
                        target.display()
                    ))
                })?;

                if old_seen.as_deref() == Some(resolved.hash.as_str()) {
                    continue;
                }

                if let Some(s_idx) = seen_line {
                    if let Some(caps) = KEY_VAL_RE.captures(&lines[s_idx].0) {
                        lines[s_idx].0 = format!(
                            "{}{}:{}{}{}{}{}",
                            &caps[1],
                            &caps[2],
                            &caps[3],
                            &caps[4],
                            resolved.hash,
                            &caps[6],
                            &caps[7]
                        );
                    }
                } else {
                    insertions.push((
                        last_kv_line,
                        (
                            format!("{field_indent}seen: {}", resolved.hash),
                            default_eol.to_string(),
                        ),
                    ));
                }

                changes.push(ReviewChange {
                    file: node_path.to_string(),
                    line: seen_line.unwrap_or(start) + 1,
                    target: target.display(),
                    old_seen,
                    new_seen: resolved.hash,
                });
            }
        }

        i = list_end;
    }

    Ok(())
}

fn plan_inline_edits(
    graph: &mut Graph,
    node_path: &str,
    is_doc: bool,
    lines: &mut [(String, String)],
    start_idx: usize,
    only_set: &HashSet<Target>,
    changes: &mut Vec<ReviewChange>,
) -> Result<(), CliError> {
    let mut fence: Option<(char, usize)> = None;
    let fence_re = Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").expect("valid fence regex");

    for (idx, (line, _)) in lines.iter_mut().enumerate().skip(start_idx) {
        if is_doc {
            if let Some((fch, flen)) = fence {
                if let Some(caps) = fence_re.captures(line) {
                    let marker = &caps[1];
                    if marker.starts_with(fch) && marker.len() >= flen && caps[2].trim().is_empty()
                    {
                        fence = None;
                    }
                }
                continue;
            }
            if let Some(caps) = fence_re.captures(line) {
                let marker = &caps[1];
                if let Some(ch) = marker.chars().next() {
                    fence = Some((ch, marker.len()));
                }
                continue;
            }
            if !line.contains("<!--") {
                continue;
            }
        }

        if !line.contains("@special:") {
            continue;
        }

        // Collect all tracked matches on this line and build replacement right-to-left.
        let mut replacements: Vec<(usize, usize, String, ReviewChange)> = Vec::new();
        for caps in INLINE_LINK_RE.captures_iter(line) {
            let Some(at_match) = caps.get(3) else {
                // Untracked inline link (no `@`) -> never modified by review.
                continue;
            };
            let raw_target = &caps[2];
            let Ok(target) = Target::parse(raw_target) else {
                continue;
            };
            if !matches_only(&target, only_set) {
                continue;
            }
            let old_seen = caps
                .get(4)
                .map(|m| m.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_lowercase());
            let resolved = graph.resolve_target(&target).ok_or_else(|| {
                CliError::MissingTarget(format!(
                    "{node_path}:{}: missing or ambiguous link target `{}`",
                    idx + 1,
                    target.display()
                ))
            })?;
            if old_seen.as_deref() == Some(resolved.hash.as_str()) {
                continue;
            }
            replacements.push((
                at_match.start(),
                at_match.end(),
                format!("@{}", resolved.hash),
                ReviewChange {
                    file: node_path.to_string(),
                    line: idx + 1,
                    target: target.display(),
                    old_seen,
                    new_seen: resolved.hash,
                },
            ));
        }

        for (start, end, rep, change) in replacements.into_iter().rev() {
            line.replace_range(start..end, &rep);
            changes.push(change);
        }
    }

    Ok(())
}

fn matches_only(target: &Target, only_set: &HashSet<Target>) -> bool {
    if only_set.is_empty() {
        return true;
    }
    if only_set.contains(target) {
        return true;
    }
    only_set.contains(&Target {
        path: target.path.clone(),
        section: None,
    })
}

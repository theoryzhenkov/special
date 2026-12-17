use crate::config::normalize_spec_path;
use crate::error::CliError;
use crate::model::Target;
use crate::project::Project;
use regex::Regex;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::LazyLock;
use tempfile::NamedTempFile;

static SHORTHAND_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r##"^(\s*-\s+)(['"]?)([^'"#@\s]+(?:#[^'"@\s]+)?)(?:@([0-9a-fA-F]+))?(['"]?)(\s*(?:#.*)?)$"##)
        .expect("valid shorthand line regex")
});
static KEY_VAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r##"^(\s*(?:-\s+)?)([A-Za-z_][A-Za-z0-9_-]*):(\s*)(['"]?)([^'"#\r\n]*?)(['"]?)(\s*(?:#.*)?)$"##)
        .expect("valid key-value regex")
});

#[derive(Debug, Clone, Serialize)]
pub struct ReviewChange {
    pub file: String,
    pub target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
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
/// Per `docs/L1-tooling#review-atomic`: if any entry that would be updated points to a missing
/// target, zero files are written and `CliError::MissingTarget` (exit 1) is returned.
pub fn run_review(
    project: &mut Project,
    file_paths: &[String],
    only_targets: &[Target],
) -> Result<Vec<ReviewChange>, CliError> {
    let only_set: HashSet<Target> = only_targets.iter().cloned().collect();
    let mut plans: Vec<PlannedWrite> = Vec::new();

    for spec_path in file_paths {
        let norm = normalize_spec_path(spec_path);
        let disk_path = project.file_path_for(&norm);
        if !disk_path.is_file() {
            return Err(CliError::MissingTarget(format!("file not found: {norm}")));
        }
        let raw = fs::read_to_string(&disk_path)
            .map_err(|e| CliError::Io(format!("failed to read {}: {e}", disk_path.display())))?;

        let (new_content, changes) = plan_file_edit(project, &norm, &raw, &only_set)?;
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

fn atomic_write(path: &PathBuf, content: &str) -> Result<(), CliError> {
    let parent = path
        .parent()
        .ok_or_else(|| CliError::Io(format!("no parent directory for {}", path.display())))?;
    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| {
        CliError::Io(format!(
            "failed to create temp file near {}: {e}",
            path.display()
        ))
    })?;
    tmp.write_all(content.as_bytes())
        .and_then(|_| tmp.flush())
        .map_err(|e| CliError::Io(format!("failed to write temp file: {e}")))?;
    tmp.persist(path)
        .map_err(|e| CliError::Io(format!("failed to replace {}: {}", path.display(), e.error)))?;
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
            } else {
                out.push((raw[start..i].to_string(), "\r".to_string()));
                i += 1;
                start = i;
                continue;
            }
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
    project: &mut Project,
    spec_path: &str,
    raw: &str,
    only_set: &HashSet<Target>,
) -> Result<(String, Vec<ReviewChange>), CliError> {
    let mut lines = split_lines_preserving_eol(raw);
    if lines.is_empty() || lines[0].0 != "---" {
        return Ok((raw.to_string(), Vec::new()));
    }

    // Find closing `---` line of frontmatter.
    let Some(fm_end) =
        lines.iter().enumerate().skip(1).find_map(
            |(idx, (l, _))| {
                if l == "---" {
                    Some(idx)
                } else {
                    None
                }
            },
        )
    else {
        return Ok((raw.to_string(), Vec::new()));
    };

    // Detect default line ending in frontmatter for inserted `seen:` lines.
    let default_eol = lines
        .first()
        .map(|(_, eol)| if eol.is_empty() { "\n" } else { eol.as_str() })
        .unwrap_or("\n")
        .to_string();

    // Locate `depends:` key at column 0 inside frontmatter (lines 1..fm_end).
    let Some(dep_start) = (1..fm_end).find(|&i| {
        let l = &lines[i].0;
        l.starts_with("depends:")
            && (l.len() == "depends:".len()
                || l["depends:".len()..].trim().is_empty()
                || l["depends:".len()..].trim_start().starts_with('#'))
    }) else {
        return Ok((raw.to_string(), Vec::new()));
    };

    // Find end of `depends:` block (exclusive).
    let mut dep_end = fm_end;
    for (i, (l, _)) in lines.iter().enumerate().take(fm_end).skip(dep_start + 1) {
        let trimmed = l.trim_start();
        let indent = l.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indent == 0 && !trimmed.starts_with('-') {
            dep_end = i;
            break;
        }
    }

    // Group lines in (dep_start + 1)..dep_end into sequence items.
    let mut item_ranges: Vec<(usize, usize)> = Vec::new();
    let mut item_indent: Option<usize> = None;
    let mut current_start: Option<usize> = None;

    for (i, (l, _)) in lines.iter().enumerate().take(dep_end).skip(dep_start + 1) {
        let trimmed = l.trim_start();
        let indent = l.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("- ") || trimmed == "-" {
            match item_indent {
                None => {
                    item_indent = Some(indent);
                    current_start = Some(i);
                }
                Some(exp) if indent == exp => {
                    if let Some(prev) = current_start {
                        item_ranges.push((prev, i));
                    }
                    current_start = Some(i);
                }
                _ => {}
            }
        }
    }
    if let Some(prev) = current_start {
        item_ranges.push((prev, dep_end));
    }

    // Track insertions (after_line_index, inserted_line) so we apply them bottom-up cleanly.
    let mut insertions: Vec<(usize, (String, String))> = Vec::new();
    let mut changes: Vec<ReviewChange> = Vec::new();

    for (start, end) in item_ranges {
        let first_line = &lines[start].0;
        let after_dash = first_line
            .trim_start()
            .strip_prefix('-')
            .unwrap_or("")
            .trim_start();

        // Distinguish full-form mapping item (`- path: ...` or `- key: ...`) vs shorthand string item.
        let is_mapping_item = KEY_VAL_RE.is_match(first_line)
            && after_dash.contains(':')
            && !after_dash.starts_with('\'')
            && !after_dash.starts_with('"');

        if !is_mapping_item {
            if let Some(caps) = SHORTHAND_LINE_RE.captures(first_line) {
                let prefix = &caps[1];
                let open_q = &caps[2];
                let raw_target = &caps[3];
                let old_seen = caps.get(4).map(|m| m.as_str().to_lowercase());
                let close_q = &caps[5];
                let trailing = &caps[6];

                let Some(target) = Target::parse(raw_target) else {
                    continue;
                };
                if !matches_only(&target, only_set) {
                    continue;
                }
                let new_hash = project.target_hash(&target).ok_or_else(|| {
                    CliError::MissingTarget(format!(
                        "{spec_path}: missing or ambiguous dependency target `{}`",
                        target.display()
                    ))
                })?;

                if old_seen.as_deref() == Some(new_hash.as_str()) {
                    continue;
                }

                let updated = format!("{prefix}{open_q}{raw_target}@{new_hash}{close_q}{trailing}");
                lines[start].0 = updated;
                changes.push(ReviewChange {
                    file: spec_path.to_string(),
                    target: target.display(),
                    old_seen,
                    new_seen: new_hash,
                });
            }
        } else {
            // Full-form mapping entry spanning `start..end`.
            let mut path_val: Option<String> = None;
            let mut sec_val: Option<String> = None;
            let mut seen_line: Option<usize> = None;
            let mut old_seen: Option<String> = None;
            let mut last_kv_line = start;
            let mut field_indent = {
                let base_indent = first_line.len() - first_line.trim_start().len();
                " ".repeat(base_indent + 2)
            };

            for (i, (l, _)) in lines.iter().enumerate().take(end).skip(start) {
                if let Some(caps) = KEY_VAL_RE.captures(l) {
                    let key = &caps[2];
                    let val = caps[5].trim();
                    last_kv_line = i;
                    if i > start {
                        let ind = l.len() - l.trim_start().len();
                        field_indent = " ".repeat(ind);
                    }
                    match key {
                        "path" => path_val = Some(normalize_spec_path(val)),
                        "section" => {
                            if !val.is_empty() {
                                sec_val = Some(val.to_string());
                            }
                        }
                        "seen" => {
                            seen_line = Some(i);
                            if !val.is_empty() {
                                old_seen = Some(val.to_lowercase());
                            }
                        }
                        _ => {}
                    }
                }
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
            let new_hash = project.target_hash(&target).ok_or_else(|| {
                CliError::MissingTarget(format!(
                    "{spec_path}: missing or ambiguous dependency target `{}`",
                    target.display()
                ))
            })?;

            if old_seen.as_deref() == Some(new_hash.as_str()) {
                continue;
            }

            if let Some(s_idx) = seen_line {
                if let Some(caps) = KEY_VAL_RE.captures(&lines[s_idx].0) {
                    let updated = format!(
                        "{}{}:{}{}{}{}{}",
                        &caps[1], &caps[2], &caps[3], &caps[4], new_hash, &caps[6], &caps[7]
                    );
                    lines[s_idx].0 = updated;
                }
            } else {
                insertions.push((
                    last_kv_line,
                    (
                        format!("{field_indent}seen: {new_hash}"),
                        default_eol.clone(),
                    ),
                ));
            }

            changes.push(ReviewChange {
                file: spec_path.to_string(),
                target: target.display(),
                old_seen,
                new_seen: new_hash,
            });
        }
    }

    // Apply insertions from bottom to top so earlier indices remain valid.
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

fn matches_only(target: &Target, only_set: &HashSet<Target>) -> bool {
    if only_set.is_empty() {
        return true;
    }
    if only_set.contains(target) {
        return true;
    }
    // File-level `--only docs/foo` also matches `docs/foo#section`.
    only_set.contains(&Target {
        path: target.path.clone(),
        section: None,
    })
}

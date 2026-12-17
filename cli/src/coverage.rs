use crate::config::normalize_spec_path;
use crate::error::CliError;
use crate::project::{build_globset, has_skipped_dir, Project};
use ignore::WalkBuilder;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Matches `spec: <path>#<id>` after common line or block comment markers.
static SPEC_COMMENT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|\s)(?:#+|//+|/\*+|--|<!--|;|%)\s*spec:\s*([A-Za-z0-9_./-]+#[A-Za-z0-9_-]+)")
        .expect("valid spec comment regex")
});

#[derive(Debug, Clone, Serialize)]
pub struct TestLink {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub kind: String, // "comment" | "file"
}

#[derive(Debug, Clone)]
pub struct CommentRef {
    pub file: String,
    pub line: usize,
    pub spec_path: String,
    pub id: String,
}

#[derive(Debug, Default)]
pub struct CoverageIndex {
    /// Map from `spec_path#id` -> list of linked test locations.
    pub links: BTreeMap<String, Vec<TestLink>>,
    /// Every `spec: path#id` comment found in scanned files (for dangling-ref detection).
    pub comment_refs: Vec<CommentRef>,
}

impl CoverageIndex {
    pub fn scan(project: &Project) -> Result<Self, CliError> {
        let mut index = CoverageIndex::default();
        let files = collect_candidate_files(project)?;

        // Build lookup from spec stem -> full spec paths for `tests/spec/<spec-name>/<id>.*`.
        let mut stem_to_specs: BTreeMap<String, Vec<(String, BTreeSet<String>)>> = BTreeMap::new();
        for (spec_path, doc) in &project.docs {
            let ids: BTreeSet<String> = doc.assertions.iter().map(|a| a.id.clone()).collect();
            if ids.is_empty() {
                continue;
            }
            stem_to_specs
                .entry(doc.stem.clone())
                .or_default()
                .push((spec_path.clone(), ids));
        }

        for file_path in files {
            let Ok(rel) = file_path.strip_prefix(&project.config.project_root) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");

            // 1. File convention: `.../spec/<spec-name>/<assertion-id>.<ext>`
            check_file_convention(rel, &rel_str, &stem_to_specs, &mut index);

            // 2. Comment convention: skip binary / non-UTF-8 / unreadable files gracefully.
            let Ok(bytes) = fs::read(&file_path) else {
                continue;
            };
            // Quick binary check: skip files containing NUL bytes or > 5 MiB.
            if bytes.len() > 5 * 1024 * 1024 || bytes.contains(&0) {
                continue;
            }
            let Ok(content) = std::str::from_utf8(&bytes) else {
                continue;
            };

            for (idx, line) in content.lines().enumerate() {
                for caps in SPEC_COMMENT_RE.captures_iter(line) {
                    let raw_ref = &caps[1];
                    let Some((p, id)) = raw_ref.split_once('#') else {
                        continue;
                    };
                    let spec_path = normalize_spec_path(p);
                    let key = format!("{spec_path}#{id}");
                    let line_no = idx + 1;
                    index.comment_refs.push(CommentRef {
                        file: rel_str.clone(),
                        line: line_no,
                        spec_path,
                        id: id.to_string(),
                    });
                    index.links.entry(key).or_default().push(TestLink {
                        file: rel_str.clone(),
                        line: Some(line_no),
                        kind: "comment".to_string(),
                    });
                }
            }
        }

        Ok(index)
    }

    pub fn links_for(&self, spec_path: &str, id: &str) -> &[TestLink] {
        let key = format!("{spec_path}#{id}");
        self.links.get(&key).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

fn collect_candidate_files(project: &Project) -> Result<Vec<PathBuf>, CliError> {
    let root = &project.config.project_root;
    let mut results = Vec::new();
    let mut seen = BTreeSet::new();

    if let Some(ref test_patterns) = project.config.tests {
        let mut dir_roots = Vec::new();
        let mut glob_patterns = Vec::new();
        for pat in test_patterns {
            let trimmed = pat.trim().trim_start_matches("./");
            if trimmed.contains('*') || trimmed.contains('?') || trimmed.contains('[') {
                glob_patterns.push(trimmed.to_string());
            } else {
                dir_roots.push(root.join(trimmed));
            }
        }

        for dir in dir_roots {
            if !dir.exists() {
                continue;
            }
            walk_into(&dir, root, project, None, &mut seen, &mut results)?;
        }

        if !glob_patterns.is_empty() {
            let gs = build_globset(&glob_patterns)?;
            walk_into(root, root, project, Some(&gs), &mut seen, &mut results)?;
        }
    } else {
        // Default: scan non-ignored project files outside `config.paths` (and always skip `.md`).
        let spec_dirs: Vec<String> = project
            .config
            .paths
            .iter()
            .filter(|p| *p != "." && !p.is_empty())
            .map(|p| p.trim_start_matches("./").trim_end_matches('/').to_string())
            .collect();

        let mut walker = WalkBuilder::new(root);
        walker.standard_filters(true);
        walker.hidden(true);

        for entry in walker.build().flatten() {
            let path = entry.path();
            if path.is_dir() {
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) == Some("md") {
                continue;
            }
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            if has_skipped_dir(rel) {
                continue;
            }
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if project.ignore_set().is_match(&rel_str) {
                continue;
            }
            if spec_dirs
                .iter()
                .any(|d| rel_str == *d || rel_str.starts_with(&format!("{d}/")))
            {
                continue;
            }
            if seen.insert(path.to_path_buf()) {
                results.push(path.to_path_buf());
            }
        }
    }

    results.sort();
    Ok(results)
}

fn walk_into(
    start: &Path,
    root: &Path,
    project: &Project,
    filter: Option<&globset::GlobSet>,
    seen: &mut BTreeSet<PathBuf>,
    results: &mut Vec<PathBuf>,
) -> Result<(), CliError> {
    let mut walker = WalkBuilder::new(start);
    walker.standard_filters(true);
    walker.hidden(false);

    for entry in walker.build().flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) == Some("md") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        if has_skipped_dir(rel) {
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if project.ignore_set().is_match(&rel_str) {
            continue;
        }
        if let Some(gs) = filter {
            if !gs.is_match(&rel_str) {
                continue;
            }
        }
        if seen.insert(path.to_path_buf()) {
            results.push(path.to_path_buf());
        }
    }
    Ok(())
}

/// Match `tests/spec/<spec-name>/<assertion-file>.<ext>` (tolerating `-`/`_` and standard test
/// prefixes/suffixes like `test_foo.py`, `foo_test.rs`, `foo.test.ts`, `foo.spec.ts`).
fn check_file_convention(
    rel: &Path,
    rel_str: &str,
    stem_to_specs: &BTreeMap<String, Vec<(String, BTreeSet<String>)>>,
    index: &mut CoverageIndex,
) {
    let comps: Vec<&str> = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    // Look for `spec/<spec-name>/<file>`
    let Some(spec_pos) = comps.iter().position(|c| *c == "spec") else {
        return;
    };
    if comps.len() < spec_pos + 3 {
        return;
    }
    let spec_name = comps[comps.len() - 2];
    let file_name = comps[comps.len() - 1];
    let Some(candidates) = stem_to_specs.get(spec_name) else {
        return;
    };

    let norm_stem = normalize_test_filename(file_name);
    for (spec_path, ids) in candidates {
        for id in ids {
            if normalize_id(id) == norm_stem {
                let key = format!("{spec_path}#{id}");
                index.links.entry(key).or_default().push(TestLink {
                    file: rel_str.to_string(),
                    line: None,
                    kind: "file".to_string(),
                });
            }
        }
    }
}

fn normalize_id(id: &str) -> String {
    id.to_lowercase().replace('_', "-")
}

fn normalize_test_filename(file_name: &str) -> String {
    let stem = file_name
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(file_name);
    let mut s = stem.to_lowercase();
    for suffix in [".test", ".spec", "_test", "-test", "_spec", "-spec"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
            break;
        }
    }
    for prefix in ["test_", "test-"] {
        if let Some(stripped) = s.strip_prefix(prefix) {
            s = stripped.to_string();
            break;
        }
    }
    s.replace('_', "-")
}

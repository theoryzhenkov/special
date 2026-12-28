use crate::config::{Config, discover_project, normalize_path};
use crate::error::CliError;
use crate::hash::{self, SyntaxIssue};
use crate::model::{Link, Node, NodeKind, SectionInfo, Target, yaml_to_json};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use serde_json::{Map, Value as JsonValue};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_SKIP_DIRS: &[&str] = &[
    ".git",
    ".jj",
    ".venv",
    "node_modules",
    "dist",
    "build",
    "target",
    "__pycache__",
    "site",
];

#[derive(Debug, Clone)]
pub struct ResolvedTarget {
    pub text: String,
    pub hash: String,
    pub tokens: usize,
    pub is_markdown: bool,
    pub disk_path: PathBuf,
}

#[derive(Debug)]
pub struct Graph {
    pub root: PathBuf,
    pub config: Config,
    /// All scanned nodes keyed by canonical path.
    pub nodes: BTreeMap<String, Node>,
    /// On-demand cache for external/unscanned files targeted by links.
    external_cache: HashMap<String, Option<Node>>,
    ephemeral_glob: GlobSet,
}

impl Graph {
    pub fn load(start_dir: &Path) -> Result<Self, CliError> {
        let (root, config) = discover_project(start_dir)?;
        let ignore_glob = build_globset(&config.ignore)?;
        let ephemeral_glob = build_globset(&config.ephemeral)?;

        let mut nodes = BTreeMap::new();
        let mut scanned_doc_disks: HashSet<PathBuf> = HashSet::new();

        // 1. Scan Markdown doc nodes under `paths`.
        for p in &config.paths {
            let scan_root = if p == "." { root.clone() } else { root.join(p) };
            if !scan_root.exists() {
                continue;
            }
            for file in walk_files(&root, &scan_root, &ignore_glob) {
                if file.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                if !scanned_doc_disks.insert(file.clone()) {
                    continue;
                }
                let node = load_doc_node(&root, &file, &config, &ephemeral_glob)?;
                nodes.insert(node.path.clone(), node);
            }
        }

        // 2. Scan code nodes under `code_paths` (or all non-ignored files outside `paths`).
        let code_roots: Vec<PathBuf> = match &config.code_paths {
            Some(cp) => cp
                .iter()
                .map(|p| if p == "." { root.clone() } else { root.join(p) })
                .filter(|p| p.exists())
                .collect(),
            None => vec![root.clone()],
        };

        let mut seen_code_disks: HashSet<PathBuf> = HashSet::new();
        for scan_root in code_roots {
            for file in walk_files(&root, &scan_root, &ignore_glob) {
                if scanned_doc_disks.contains(&file) || !seen_code_disks.insert(file.clone()) {
                    continue;
                }
                if file.extension().and_then(|e| e.to_str()) == Some("md") {
                    // Markdown outside `paths` is only loaded on demand if targeted.
                    continue;
                }
                if let Some(node) = try_load_code_node(&root, &file, &ephemeral_glob) {
                    nodes.insert(node.path.clone(), node);
                }
            }
        }

        Ok(Self {
            root,
            config,
            nodes,
            external_cache: HashMap::new(),
            ephemeral_glob,
        })
    }

    pub fn is_ephemeral_path(&self, rel_path: &str) -> bool {
        self.ephemeral_glob.is_match(rel_path)
    }

    /// Resolve a canonical node path to a file on disk.
    pub fn disk_path_for(&self, canonical_path: &str) -> Option<PathBuf> {
        if let Some(node) = self.nodes.get(canonical_path) {
            return Some(node.disk_path.clone());
        }
        let exact = self.root.join(canonical_path);
        if exact.is_file() {
            return Some(exact);
        }
        let with_md = self.root.join(format!("{canonical_path}.md"));
        if with_md.is_file() {
            return Some(with_md);
        }
        None
    }

    /// Look up a node in scanned nodes or load it on demand from disk.
    pub fn get_or_load_node(&mut self, canonical_path: &str) -> Option<&Node> {
        if self.nodes.contains_key(canonical_path) {
            return self.nodes.get(canonical_path);
        }
        if !self.external_cache.contains_key(canonical_path) {
            let loaded = self.disk_path_for(canonical_path).and_then(|disk| {
                let is_md = disk.extension().and_then(|e| e.to_str()) == Some("md");
                if is_md {
                    load_doc_node(&self.root, &disk, &self.config, &self.ephemeral_glob).ok()
                } else {
                    load_code_node_any(&self.root, &disk, &self.ephemeral_glob)
                }
            });
            self.external_cache
                .insert(canonical_path.to_string(), loaded);
        }
        self.external_cache
            .get(canonical_path)
            .and_then(|opt| opt.as_ref())
    }

    /// Resolve a target (`path` or `path#id`) to its extracted text, content hash, and token count.
    pub fn resolve_target(&mut self, target: &Target) -> Option<ResolvedTarget> {
        let node = self.get_or_load_node(&target.path)?;
        let is_markdown = node.kind == NodeKind::Doc;
        let disk_path = node.disk_path.clone();
        match &target.section {
            None => Some(ResolvedTarget {
                text: node.body.clone(),
                hash: node.hash.clone(),
                tokens: node.tokens,
                is_markdown,
                disk_path,
            }),
            Some(sec_id) => {
                let sec = node.sections.iter().find(|s| s.id == *sec_id)?;
                Some(ResolvedTarget {
                    text: sec.text.clone(),
                    hash: sec.hash.clone(),
                    tokens: sec.tokens,
                    is_markdown,
                    disk_path,
                })
            }
        }
    }

    /// Returns whether a link is stale (needs review) or valid.
    /// Returns `None` if the target is dangling.
    pub fn is_link_stale(&mut self, link: &Link) -> Option<bool> {
        let resolved = self.resolve_target(&link.target)?;
        let stale = match &link.seen {
            Some(s) => s != &resolved.hash,
            None => link.tracked,
        };
        Some(stale)
    }
}

fn walk_files(root: &Path, scan_root: &Path, ignore_glob: &GlobSet) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut walker = WalkBuilder::new(scan_root);
    walker.standard_filters(true);
    walker.hidden(false);
    for entry in walker.build().flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        if has_skipped_dir(rel) {
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if ignore_glob.is_match(&rel_str) {
            continue;
        }
        out.push(p.to_path_buf());
    }
    out.sort();
    out
}

pub fn build_globset(patterns: &[String]) -> Result<GlobSet, CliError> {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        let glob =
            Glob::new(pat).map_err(|e| CliError::Config(format!("invalid glob `{pat}`: {e}")))?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|e| CliError::Config(format!("failed to compile globs: {e}")))
}

pub fn has_skipped_dir(rel: &Path) -> bool {
    rel.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|s| DEFAULT_SKIP_DIRS.contains(&s))
    })
}

fn read_text_if_non_binary(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let check_len = bytes.len().min(8192);
    if bytes[..check_len].contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn load_doc_node(
    root: &Path,
    disk_path: &Path,
    config: &Config,
    ephemeral_glob: &GlobSet,
) -> Result<Node, CliError> {
    let rel = disk_path
        .strip_prefix(root)
        .unwrap_or(disk_path)
        .to_string_lossy()
        .replace('\\', "/");
    let canonical = normalize_path(&rel);
    let ephemeral = ephemeral_glob.is_match(&rel) || ephemeral_glob.is_match(&canonical);

    let raw = fs::read_to_string(disk_path)
        .map_err(|e| CliError::Io(format!("failed to read {}: {e}", disk_path.display())))?;
    let split = hash::split_frontmatter(&raw);
    let body_hash = hash::content_hash(&split.body);
    let tokens = hash::approx_tokens(&split.body);

    let mut meta = Map::new();
    let mut summary = None;
    let mut code_globs = Vec::new();
    let mut links = Vec::new();
    let mut syntax_issues = Vec::new();

    if split.has_frontmatter {
        match serde_yaml::from_str::<serde_yaml::Value>(&split.frontmatter) {
            Ok(serde_yaml::Value::Null) => {}
            Ok(serde_yaml::Value::Mapping(map)) => {
                if let JsonValue::Object(obj) =
                    yaml_to_json(serde_yaml::Value::Mapping(map.clone()))
                {
                    meta = obj;
                }
                if let Some(JsonValue::String(s)) = meta.get("summary") {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        summary = Some(trimmed.to_string());
                    }
                }
                // Extract code globs.
                if let Some(JsonValue::Array(arr)) = meta.get(&config.code_field) {
                    for item in arr {
                        if let JsonValue::String(s) = item {
                            code_globs.push(s.clone());
                        }
                    }
                }
                // Extract configured link fields with line numbers from raw frontmatter text.
                let fm_lines: Vec<&str> = split.frontmatter.split('\n').collect();
                for (link_kind, link_def) in &config.links {
                    if let Some(val) = map.get(serde_yaml::Value::String(link_kind.clone())) {
                        parse_frontmatter_links(
                            link_kind,
                            link_def.seen,
                            link_def.bundle,
                            val,
                            &fm_lines,
                            &mut links,
                            &mut syntax_issues,
                        );
                    }
                }
            }
            Ok(_) => {
                syntax_issues.push(SyntaxIssue {
                    line: 1,
                    message: "frontmatter must be a YAML mapping".to_string(),
                });
            }
            Err(e) => {
                syntax_issues.push(SyntaxIssue {
                    line: 1,
                    message: format!("invalid YAML frontmatter: {e}"),
                });
            }
        }
    }

    let scan = hash::scan_text(&split.body, true, split.body_start_line);
    syntax_issues.extend(scan.syntax_issues);
    for m in scan.inline_links {
        if let Ok(target) = Target::parse(&m.raw_target) {
            links.push(Link {
                kind: "inline".to_string(),
                target,
                local: m.enclosing_region,
                seen: m.seen,
                tracked: m.tracked,
                bundle: true,
                line: m.line,
            });
        } else {
            syntax_issues.push(SyntaxIssue {
                line: m.line,
                message: format!("invalid @special target `{}`", m.raw_target),
            });
        }
    }

    let sections = scan
        .sections
        .into_iter()
        .map(SectionInfo::from_extracted)
        .collect();

    Ok(Node {
        path: canonical,
        disk_path: disk_path.to_path_buf(),
        kind: NodeKind::Doc,
        ephemeral,
        tokens,
        hash: body_hash,
        summary,
        meta,
        code_globs,
        sections,
        duplicate_ids: scan.duplicate_ids,
        syntax_issues,
        links,
        body: split.body,
    })
}

/// Only include a code file in `Graph.nodes` if it declares at least one `@special` marker/region/issue.
fn try_load_code_node(root: &Path, disk_path: &Path, ephemeral_glob: &GlobSet) -> Option<Node> {
    let raw = read_text_if_non_binary(disk_path)?;
    if !raw.contains("@special") {
        return None;
    }
    let node = build_code_node(root, disk_path, &raw, ephemeral_glob);
    if node.sections.is_empty()
        && node.links.is_empty()
        && node.duplicate_ids.is_empty()
        && node.syntax_issues.is_empty()
    {
        return None;
    }
    Some(node)
}

fn load_code_node_any(root: &Path, disk_path: &Path, ephemeral_glob: &GlobSet) -> Option<Node> {
    let raw = read_text_if_non_binary(disk_path)?;
    Some(build_code_node(root, disk_path, &raw, ephemeral_glob))
}

fn build_code_node(root: &Path, disk_path: &Path, raw: &str, ephemeral_glob: &GlobSet) -> Node {
    let rel = disk_path
        .strip_prefix(root)
        .unwrap_or(disk_path)
        .to_string_lossy()
        .replace('\\', "/");
    let canonical = normalize_path(&rel);
    let ephemeral = ephemeral_glob.is_match(&rel);

    let body = hash::lf(raw);
    let file_hash = hash::content_hash(&body);
    let tokens = hash::approx_tokens(&body);
    let scan = hash::scan_text(&body, false, 1);

    let mut syntax_issues = scan.syntax_issues;
    let mut links = Vec::new();
    for m in scan.inline_links {
        if let Ok(target) = Target::parse(&m.raw_target) {
            links.push(Link {
                kind: "inline".to_string(),
                target,
                local: m.enclosing_region,
                seen: m.seen,
                tracked: m.tracked,
                bundle: true,
                line: m.line,
            });
        } else {
            syntax_issues.push(SyntaxIssue {
                line: m.line,
                message: format!("invalid @special target `{}`", m.raw_target),
            });
        }
    }

    let sections = scan
        .sections
        .into_iter()
        .map(SectionInfo::from_extracted)
        .collect();

    Node {
        path: canonical,
        disk_path: disk_path.to_path_buf(),
        kind: NodeKind::Code,
        ephemeral,
        tokens,
        hash: file_hash,
        summary: None,
        meta: Map::new(),
        code_globs: Vec::new(),
        sections,
        duplicate_ids: scan.duplicate_ids,
        syntax_issues,
        links,
        body,
    }
}

fn parse_frontmatter_links(
    link_kind: &str,
    default_seen: bool,
    bundle: bool,
    val: &serde_yaml::Value,
    fm_lines: &[&str],
    out: &mut Vec<Link>,
    syntax_issues: &mut Vec<SyntaxIssue>,
) {
    let Some(seq) = val.as_sequence() else {
        if !val.is_null() {
            syntax_issues.push(SyntaxIssue {
                line: find_key_line(fm_lines, link_kind).unwrap_or(2),
                message: format!("`{link_kind}` must be a YAML list"),
            });
        }
        return;
    };

    let item_lines = collect_list_item_lines(fm_lines, link_kind);

    for (idx, item) in seq.iter().enumerate() {
        let line = item_lines.get(idx).copied().unwrap_or(2);
        match item {
            serde_yaml::Value::String(s) => {
                let trimmed = s.trim();
                let (raw_target, seen, explicit_at) = if let Some((t, h)) = trimmed.split_once('@')
                {
                    let h = h.trim();
                    let seen_opt = if h.is_empty() {
                        None
                    } else {
                        Some(h.to_lowercase())
                    };
                    (t.trim(), seen_opt, true)
                } else {
                    (trimmed, None, false)
                };
                match Target::parse(raw_target) {
                    Ok(target) => out.push(Link {
                        kind: link_kind.to_string(),
                        target,
                        local: None,
                        seen,
                        tracked: default_seen || explicit_at,
                        bundle,
                        line,
                    }),
                    Err(e) => syntax_issues.push(SyntaxIssue {
                        line,
                        message: format!("invalid `{link_kind}` target `{trimmed}`: {e}"),
                    }),
                }
            }
            serde_yaml::Value::Mapping(m) => {
                let get_str = |k: &str| {
                    m.get(serde_yaml::Value::String(k.to_string()))
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                };
                let Some(raw_path) = get_str("path") else {
                    syntax_issues.push(SyntaxIssue {
                        line,
                        message: format!("`{link_kind}` mapping entry missing `path`"),
                    });
                    continue;
                };
                let section = get_str("section");
                let local = get_str("local");
                let seen = get_str("seen").map(|s| s.to_lowercase());
                let target = Target {
                    path: normalize_path(&raw_path),
                    section,
                };
                out.push(Link {
                    kind: link_kind.to_string(),
                    target,
                    local,
                    seen,
                    tracked: default_seen,
                    bundle,
                    line,
                });
            }
            _ => {
                syntax_issues.push(SyntaxIssue {
                    line,
                    message: format!("`{link_kind}` entry must be a string or mapping"),
                });
            }
        }
    }
}

fn find_key_line(fm_lines: &[&str], key: &str) -> Option<usize> {
    let prefix = format!("{key}:");
    for (idx, line) in fm_lines.iter().enumerate() {
        if line.starts_with(&prefix) {
            // +2 because line 1 is opening `---` and idx is 0-based.
            return Some(idx + 2);
        }
    }
    None
}

fn collect_list_item_lines(fm_lines: &[&str], key: &str) -> Vec<usize> {
    let prefix = format!("{key}:");
    let mut lines = Vec::new();
    let mut in_key = false;
    for (idx, line) in fm_lines.iter().enumerate() {
        if !in_key {
            if line.starts_with(&prefix) {
                in_key = true;
            }
            continue;
        }
        // A new top-level key ends this list.
        if !line.is_empty()
            && !line.starts_with(' ')
            && !line.starts_with('\t')
            && !line.starts_with('#')
        {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") || trimmed == "-" {
            lines.push(idx + 2);
        }
    }
    lines
}

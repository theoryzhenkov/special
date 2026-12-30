use crate::config::{Config, discover_project, normalize_path};
use crate::error::CliError;
use crate::hash::{self, SyntaxIssue};
use crate::model::{Link, Node, NodeKind, SectionInfo, Target, index_sections, yaml_to_json};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::{DirEntry, WalkBuilder, WalkState};
use rayon::prelude::*;
use serde_json::{Map, Value as JsonValue};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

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

#[derive(Debug, Clone, Copy)]
pub struct ResolvedTarget<'a> {
    pub text: &'a str,
    pub hash: &'a str,
    pub tokens: usize,
    pub is_markdown: bool,
    pub disk_path: &'a Path,
}

#[derive(Debug)]
pub struct Graph {
    pub root: PathBuf,
    pub config: Config,
    /// All scanned nodes keyed by canonical path.
    pub nodes: BTreeMap<String, Node>,
    /// Files outside the scan that links point to. `None` if there is no such file.
    external: HashMap<String, Option<Node>>,
    ephemeral_glob: GlobSet,
}

/// Threads for finding and reading files. With more, macOS spends the time on file system locks:
/// checking nixpkgs (56,000 files) takes 0.7 s with 4 threads and 3.5 s with 16.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

impl Graph {
    // @special: docs/L1-graph#discovery@189d1488b084
    pub fn load(start_dir: &Path) -> Result<Self, CliError> {
        // Fails if the pool is already set up, which is fine.
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(threads())
            .build_global();
        let (root, config) = discover_project(start_dir)?;
        let ignore_glob = build_globset(&config.ignore)?;
        let ephemeral_glob = build_globset(&config.ephemeral)?;

        // 1. Markdown doc nodes under `paths`.
        let mut doc_files = Vec::new();
        for p in &config.paths {
            let scan_root = if p == "." { root.clone() } else { root.join(p) };
            if scan_root.exists() {
                doc_files.extend(
                    walk_files(&root, &scan_root, &ignore_glob)
                        .into_iter()
                        .filter(|file| is_markdown(file)),
                );
            }
        }
        let mut seen: HashSet<PathBuf> = HashSet::new();
        doc_files.retain(|file| seen.insert(file.clone()));
        let docs: Vec<Node> = doc_files
            .par_iter()
            .map(|file| load_doc_node(&root, file, &config, &ephemeral_glob))
            .collect::<Result<_, _>>()?;

        // 2. Code nodes under `code_paths` (or all non-ignored files outside `paths`).
        let code_roots: Vec<PathBuf> = match &config.code_paths {
            Some(cp) => cp
                .iter()
                .map(|p| if p == "." { root.clone() } else { root.join(p) })
                .filter(|p| p.exists())
                .collect(),
            None => vec![root.clone()],
        };
        let mut code_files = Vec::new();
        for scan_root in code_roots {
            // Markdown outside `paths` is only loaded on demand if targeted.
            code_files.extend(
                walk_files(&root, &scan_root, &ignore_glob)
                    .into_iter()
                    .filter(|file| !is_markdown(file)),
            );
        }
        code_files.retain(|file| seen.insert(file.clone()));
        let code: Vec<Node> = code_files
            .par_iter()
            .filter_map(|file| try_load_code_node(&root, file, &ephemeral_glob))
            .collect();

        let nodes = docs
            .into_iter()
            .chain(code)
            .map(|node| (node.path.clone(), node))
            .collect();

        Ok(Self {
            root,
            config,
            nodes,
            external: HashMap::new(),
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

    fn load_external(&self, canonical_path: &str) -> Option<Node> {
        let disk = self.disk_path_for(canonical_path)?;
        if is_markdown(&disk) {
            load_doc_node(&self.root, &disk, &self.config, &self.ephemeral_glob).ok()
        } else {
            load_code_node_any(&self.root, &disk, &self.ephemeral_glob)
        }
    }

    /// Load every file that a scanned node links to, so that `resolve` finds them all.
    pub fn load_link_targets(&mut self) {
        let missing: HashSet<&str> = self
            .nodes
            .values()
            .flat_map(|node| &node.links)
            .map(|link| link.target.path.as_str())
            .filter(|path| !self.nodes.contains_key(*path) && !self.external.contains_key(*path))
            .collect();
        let loaded: Vec<(String, Option<Node>)> = missing
            .into_par_iter()
            .map(|path| (path.to_string(), self.load_external(path)))
            .collect();
        self.external.extend(loaded);
    }

    /// Look up a node in scanned nodes or load it on demand from disk.
    pub fn get_or_load_node(&mut self, canonical_path: &str) -> Option<&Node> {
        if !self.nodes.contains_key(canonical_path) && !self.external.contains_key(canonical_path) {
            let loaded = self.load_external(canonical_path);
            self.external.insert(canonical_path.to_string(), loaded);
        }
        self.node(canonical_path)
    }

    /// A node that is already loaded.
    pub fn node(&self, canonical_path: &str) -> Option<&Node> {
        self.nodes
            .get(canonical_path)
            .or_else(|| self.external.get(canonical_path)?.as_ref())
    }

    /// Resolve a target (`path` or `path#id`) in a node that is already loaded.
    pub fn resolve(&self, target: &Target) -> Option<ResolvedTarget<'_>> {
        let node = self.node(&target.path)?;
        let (text, hash, tokens) = match &target.section {
            None => (node.body.as_str(), &node.hash, node.tokens),
            Some(id) => {
                let section = node.section(id)?;
                (
                    &node.body[section.range.clone()],
                    &section.hash,
                    section.tokens,
                )
            }
        };
        Some(ResolvedTarget {
            text,
            hash,
            tokens,
            is_markdown: node.kind == NodeKind::Doc,
            disk_path: &node.disk_path,
        })
    }

    /// Resolve a target, loading its file from disk if needed.
    pub fn resolve_target(&mut self, target: &Target) -> Option<ResolvedTarget<'_>> {
        self.get_or_load_node(&target.path)?;
        self.resolve(target)
    }

    /// Whether a link needs review. `None` if its target is dangling or not loaded.
    pub fn is_link_stale(&self, link: &Link) -> Option<bool> {
        let resolved = self.resolve(&link.target)?;
        Some(link.is_stale(resolved.hash))
    }
}

fn is_markdown(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("md")
}

/// All files under `scan_root` that are not ignored, sorted.
fn walk_files(root: &Path, scan_root: &Path, ignore_glob: &GlobSet) -> Vec<PathBuf> {
    let (sender, receiver) = mpsc::channel();
    WalkBuilder::new(scan_root)
        .standard_filters(true)
        .hidden(false)
        .filter_entry(|entry| entry.depth() == 0 || !is_skipped_dir(entry.file_name()))
        .threads(threads())
        .build_parallel()
        .run(|| {
            let sender = sender.clone();
            Box::new(move |entry| {
                if let Ok(entry) = entry
                    && let Some(path) = scannable_file(root, &entry, ignore_glob)
                {
                    let _ = sender.send(path);
                }
                WalkState::Continue
            })
        });
    drop(sender);
    let mut out: Vec<PathBuf> = receiver.into_iter().collect();
    out.sort();
    out
}

fn scannable_file(root: &Path, entry: &DirEntry, ignore_glob: &GlobSet) -> Option<PathBuf> {
    let path = entry.path();
    // The walker already knows the type of everything but a symlink's target.
    let is_file = match entry.file_type() {
        Some(kind) if !kind.is_symlink() => kind.is_file(),
        _ => path.is_file(),
    };
    if !is_file {
        return None;
    }
    let rel = path.strip_prefix(root).ok()?;
    if has_skipped_dir(rel) {
        return None;
    }
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    (!ignore_glob.is_match(&rel_str)).then(|| path.to_path_buf())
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
    rel.components().any(|c| is_skipped_dir(c.as_os_str()))
}

fn is_skipped_dir(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|s| DEFAULT_SKIP_DIRS.contains(&s))
}

/// Reads a text file, giving up after the first 8 KiB if it looks binary.
fn read_text_if_non_binary(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.by_ref().take(8192).read_to_end(&mut bytes).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    if bytes.len() == 8192 {
        file.read_to_end(&mut bytes).ok()?;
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

    let sections: Vec<SectionInfo> = scan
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
        section_index: index_sections(&sections),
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
    if !raw.contains(hash::MARKER) {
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

    let body = hash::lf(raw).into_owned();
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

    let sections: Vec<SectionInfo> = scan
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
        section_index: index_sections(&sections),
        sections,
        duplicate_ids: scan.duplicate_ids,
        syntax_issues,
        links,
        body,
    }
}

// @special: docs/L1-graph#frontmatter-links@c4cfc1a5bf1d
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
        if hash::ends_yaml_list(line) {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") || trimmed == "-" {
            lines.push(idx + 2);
        }
    }
    lines
}

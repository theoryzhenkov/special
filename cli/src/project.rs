use crate::config::{normalize_rel_path, normalize_spec_path, Config};
use crate::error::CliError;
use crate::hash;
use crate::model::{SpecDoc, Target};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_SKIP_DIRS: &[&str] = &[
    ".git",
    ".jj",
    ".venv",
    "venv",
    "node_modules",
    "dist",
    "build",
    "target",
    "__pycache__",
    "site",
];

pub struct Project {
    pub config: Config,
    /// All SPECial docs discovered under `config.paths`, keyed by normalized path (no `.md`).
    pub docs: BTreeMap<String, SpecDoc>,
    /// External markdown files outside `config.paths` loaded on demand as `depends`/`context` targets.
    external_cache: BTreeMap<String, Option<SpecDoc>>,
    ignore_set: GlobSet,
}

impl Project {
    pub fn load(config: Config) -> Result<Self, CliError> {
        let ignore_set = build_globset(&config.ignore)?;
        let mut docs = BTreeMap::new();

        for raw_dir in &config.paths {
            let scan_root = if raw_dir == "." || raw_dir.is_empty() {
                config.project_root.clone()
            } else {
                config.project_root.join(raw_dir)
            };
            if !scan_root.exists() {
                continue;
            }

            let mut walker = WalkBuilder::new(&scan_root);
            walker.standard_filters(false);
            walker.hidden(false);

            for entry in walker.build() {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => return Err(CliError::Io(format!("walk error: {e}"))),
                };
                let path = entry.path();
                if path.is_dir() {
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Ok(rel) = path.strip_prefix(&config.project_root) else {
                    continue;
                };
                if has_skipped_dir(rel) {
                    continue;
                }
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if ignore_set.is_match(&rel_str) {
                    continue;
                }
                let spec_path = normalize_spec_path(&rel_str);
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let raw = fs::read_to_string(path)
                    .map_err(|e| CliError::Io(format!("failed to read {}: {e}", path.display())))?;
                docs.insert(spec_path.clone(), SpecDoc::parse(spec_path, stem, raw));
            }
        }

        Ok(Project {
            config,
            docs,
            external_cache: BTreeMap::new(),
            ignore_set,
        })
    }

    /// Look up a spec doc in `docs`, or lazily read a Markdown file outside `paths`
    /// (per `docs/L1-tooling#scan-paths`: other Markdown files are read only as edge targets).
    pub fn get_or_load_doc(&mut self, spec_path: &str) -> Option<&SpecDoc> {
        let norm = normalize_spec_path(spec_path);
        if self.docs.contains_key(&norm) {
            return self.docs.get(&norm);
        }
        if !self.external_cache.contains_key(&norm) {
            let file_path = self.file_path_for(&norm);
            let loaded = if file_path.is_file() {
                fs::read_to_string(&file_path).ok().map(|raw| {
                    let stem = file_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                        .to_string();
                    SpecDoc::parse(norm.clone(), stem, raw)
                })
            } else {
                None
            };
            self.external_cache.insert(norm.clone(), loaded);
        }
        self.external_cache.get(&norm).and_then(|o| o.as_ref())
    }

    pub fn file_path_for(&self, spec_path: &str) -> PathBuf {
        let norm = normalize_spec_path(spec_path);
        self.config.project_root.join(format!("{norm}.md"))
    }

    /// Resolve target text (whole body, anchored section, or assertion row).
    pub fn resolve_target_text(&mut self, target: &Target) -> Option<String> {
        let doc = self.get_or_load_doc(&target.path)?;
        match &target.section {
            None => Some(doc.body.clone()),
            Some(sec) => hash::extract(&doc.body, sec),
        }
    }

    /// Compute the content hash of a target, or `None` if missing/ambiguous.
    pub fn target_hash(&mut self, target: &Target) -> Option<String> {
        let text = self.resolve_target_text(target)?;
        Some(hash::content_hash(&text))
    }

    /// Reverse dependencies computed strictly from `depends` entries across scanned docs.
    pub fn dependents_of(&self, target: &Target) -> Vec<String> {
        let mut out = Vec::new();
        for (path, doc) in &self.docs {
            let matches = doc.depends.iter().any(|dep| {
                if dep.path != target.path {
                    return false;
                }
                match &target.section {
                    None => true,
                    Some(sec) => dep.section.as_deref() == Some(sec.as_str()),
                }
            });
            if matches {
                out.push(path.clone());
            }
        }
        out
    }

    /// Check whether a spec's `code` globs match any of the given project-relative paths.
    pub fn doc_matches_code(&self, doc: &SpecDoc, code_paths: &[String]) -> Result<bool, CliError> {
        if doc.code.is_empty() {
            return Ok(false);
        }
        let set = build_globset(&doc.code)?;
        for raw in code_paths {
            let norm = normalize_rel_path(raw, &self.config.project_root);
            if set.is_match(&norm) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn ignore_set(&self) -> &GlobSet {
        &self.ignore_set
    }
}

pub fn build_globset(patterns: &[String]) -> Result<GlobSet, CliError> {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        let norm = pat.trim().trim_start_matches("./");
        if norm.is_empty() {
            continue;
        }
        let glob = GlobBuilder::new(norm)
            .literal_separator(true)
            .build()
            .map_err(|e| CliError::Config(format!("invalid glob `{pat}`: {e}")))?;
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

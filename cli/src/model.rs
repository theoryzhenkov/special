use crate::config::normalize_path;
use crate::error::CliError;
use crate::hash::{AnchorKind, SyntaxIssue};
use serde::Serialize;
use serde_json::{Map, Value as JsonValue};
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

// @special: docs/L1-graph#addresses@9bcbac1078ea
/// A canonical address: `path` or `path#id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Target {
    pub path: String,
    pub section: Option<String>,
}

impl Target {
    pub fn parse(raw: &str) -> Result<Self, CliError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CliError::Usage("empty target".into()));
        }
        if let Some((path, sec)) = trimmed.split_once('#') {
            let p = normalize_path(path);
            let s = sec.trim();
            if p.is_empty() || s.is_empty() {
                return Err(CliError::Usage(format!("invalid target `{raw}`")));
            }
            Ok(Self {
                path: p,
                section: Some(s.to_string()),
            })
        } else {
            Ok(Self {
                path: normalize_path(trimmed),
                section: None,
            })
        }
    }

    pub fn display(&self) -> String {
        match &self.section {
            Some(sec) => format!("{}#{sec}", self.path),
            None => self.path.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Doc,
    Code,
}

#[derive(Debug, Clone, Serialize)]
pub struct SectionInfo {
    pub id: String,
    pub kind: String,
    pub line: usize,
    pub tokens: usize,
    pub hash: String,
    /// Where the section is in the node's `body`.
    #[serde(skip)]
    pub range: Range<usize>,
}

impl SectionInfo {
    pub fn from_extracted(e: crate::hash::ExtractedSection) -> Self {
        Self {
            id: e.id,
            kind: match e.kind {
                AnchorKind::Heading => "heading".to_string(),
                AnchorKind::Region => "region".to_string(),
            },
            line: e.line,
            tokens: e.tokens,
            hash: e.hash,
            range: e.range,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Link {
    /// Frontmatter field name (`depends`, `see`, …) or `"inline"` for code `@special:` comments.
    pub kind: String,
    pub target: Target,
    /// Local section/region in the source file (`local:` in frontmatter, or enclosing region in code).
    pub local: Option<String>,
    /// Recorded `@seen` hash, if any.
    pub seen: Option<String>,
    /// True if missing `@seen` counts as stale (frontmatter `seen = true` or inline `@`/`@hash`).
    pub tracked: bool,
    /// True if `read --depth N` should follow this link.
    pub bundle: bool,
    /// 1-based line number in the source file.
    pub line: usize,
}

impl Link {
    // @special: docs/L1-graph#staleness@93a5a2668a30
    /// Whether the target has changed since the link was reviewed, given the target's hash.
    pub fn is_stale(&self, current: &str) -> bool {
        match &self.seen {
            Some(seen) => seen != current,
            None => self.tracked,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    pub path: String,
    pub disk_path: PathBuf,
    pub kind: NodeKind,
    pub ephemeral: bool,
    pub tokens: usize,
    pub hash: String,
    pub summary: Option<String>,
    pub meta: Map<String, JsonValue>,
    pub code_globs: Vec<String>,
    pub sections: Vec<SectionInfo>,
    pub duplicate_ids: Vec<(String, usize)>,
    pub syntax_issues: Vec<SyntaxIssue>,
    pub links: Vec<Link>,
    pub body: String,
    /// Position in `sections` by ID.
    pub section_index: HashMap<String, usize>,
}

impl Node {
    pub fn section(&self, id: &str) -> Option<&SectionInfo> {
        self.section_index.get(id).map(|&i| &self.sections[i])
    }
}

pub fn index_sections(sections: &[SectionInfo]) -> HashMap<String, usize> {
    sections
        .iter()
        .enumerate()
        .map(|(i, section)| (section.id.clone(), i))
        .collect()
}

/// Convert a `serde_yaml::Value` into a `serde_json::Value` without panicking on non-string keys.
pub fn yaml_to_json(val: serde_yaml::Value) -> JsonValue {
    match val {
        serde_yaml::Value::Null => JsonValue::Null,
        serde_yaml::Value::Bool(b) => JsonValue::Bool(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                JsonValue::Number(i.into())
            } else if let Some(u) = n.as_u64() {
                JsonValue::Number(u.into())
            } else if let Some(f) = n.as_f64() {
                serde_json::Number::from_f64(f)
                    .map(JsonValue::Number)
                    .unwrap_or(JsonValue::Null)
            } else {
                JsonValue::Null
            }
        }
        serde_yaml::Value::String(s) => JsonValue::String(s),
        serde_yaml::Value::Sequence(seq) => {
            JsonValue::Array(seq.into_iter().map(yaml_to_json).collect())
        }
        serde_yaml::Value::Mapping(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let key = match k {
                    serde_yaml::Value::String(s) => s,
                    serde_yaml::Value::Number(n) => n.to_string(),
                    serde_yaml::Value::Bool(b) => b.to_string(),
                    other => format!("{other:?}"),
                };
                out.insert(key, yaml_to_json(v));
            }
            JsonValue::Object(out)
        }
        serde_yaml::Value::Tagged(t) => yaml_to_json(t.value),
    }
}

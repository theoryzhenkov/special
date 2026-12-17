use crate::config::normalize_spec_path;
use crate::hash::{self, IdKind};
use regex::Regex;
use serde::Serialize;
use serde_yaml::Value;
use std::sync::LazyLock;

static SHORTHAND_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([^#@]+?)(?:#([^@]+))?(?:@([0-9a-fA-F]+))?$").expect("valid shorthand regex")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    Permanent,
    Ephemeral,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Target {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

impl Target {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let (path_part, sec_part) = match trimmed.split_once('#') {
            Some((p, s)) => (p, Some(s.trim().to_string()).filter(|s| !s.is_empty())),
            None => (trimmed, None),
        };
        let path = normalize_spec_path(path_part);
        if path.is_empty() {
            return None;
        }
        Some(Target {
            path,
            section: sec_part,
        })
    }

    pub fn display(&self) -> String {
        match &self.section {
            Some(sec) => format!("{}#{sec}", self.path),
            None => self.path.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DepEntry {
    pub path: String,
    pub section: Option<String>,
    pub local: Option<String>,
    pub seen: Option<String>,
    /// 1-based line number in the file where this entry starts (if located).
    pub line: Option<usize>,
}

impl DepEntry {
    pub fn target(&self) -> Target {
        Target {
            path: self.path.clone(),
            section: self.section.clone(),
        }
    }

    pub fn target_display(&self) -> String {
        self.target().display()
    }
}

#[derive(Debug, Clone)]
pub struct Assertion {
    pub id: String,
    pub severity: String,
    pub text: String,
    /// 1-based line number in the file.
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct DeviationRow {
    pub reference: String,
    pub spec_says: String,
    pub reality: String,
    pub rationale: String,
    pub disposition: Option<String>,
    /// 1-based line number in the file.
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct SpecDoc {
    /// Project-root-relative path without `.md`.
    pub path: String,
    /// Filename stem (e.g. `L1-tooling`).
    pub stem: String,
    pub raw: String,
    pub has_frontmatter: bool,
    pub frontmatter_raw: String,
    pub frontmatter_error: Option<String>,
    pub body: String,
    pub body_start_line: usize,
    pub tokens: usize,

    pub scope: Option<String>,
    pub summary: Option<String>,
    pub doc_type: Option<String>,
    pub lifecycle_raw: Option<String>,
    pub status: Option<String>,
    pub depends: Vec<DepEntry>,
    pub context: Vec<(String, Option<usize>)>,
    pub code: Vec<String>,
    pub satisfies: Vec<(String, Option<usize>)>,

    pub assertions: Vec<Assertion>,
    pub deviations: Vec<DeviationRow>,
}

impl SpecDoc {
    pub fn parse(path: String, stem: String, raw: String) -> Self {
        let split = hash::split_frontmatter(&raw);
        let tokens = hash::token_size(&split.body);
        let assertions = hash::scan_ids(&split.body)
            .into_iter()
            .filter_map(|occ| match occ.kind {
                IdKind::Assertion { severity, text } => Some(Assertion {
                    id: occ.id,
                    severity,
                    text,
                    line: split.body_start_line + occ.body_line,
                }),
                IdKind::Heading { .. } => None,
            })
            .collect();

        let mut doc = SpecDoc {
            path,
            stem,
            raw,
            has_frontmatter: split.has_frontmatter,
            frontmatter_raw: split.frontmatter.clone(),
            frontmatter_error: None,
            body: split.body,
            body_start_line: split.body_start_line,
            tokens,
            scope: None,
            summary: None,
            doc_type: None,
            lifecycle_raw: None,
            status: None,
            depends: Vec::new(),
            context: Vec::new(),
            code: Vec::new(),
            satisfies: Vec::new(),
            assertions,
            deviations: Vec::new(),
        };

        if !doc.has_frontmatter {
            return doc;
        }

        let fm_lines: Vec<&str> = doc.frontmatter_raw.split('\n').collect();
        match serde_yaml::from_str::<Value>(&doc.frontmatter_raw) {
            Ok(Value::Mapping(map)) => {
                doc.scope = get_string(&map, "scope");
                doc.summary = get_string(&map, "summary");
                doc.doc_type = get_string(&map, "type");
                doc.lifecycle_raw = get_string(&map, "lifecycle");
                doc.status = get_string(&map, "status");
                doc.code = get_string_list(&map, "code");

                let dep_lines = find_list_item_lines(&fm_lines, "depends");
                if let Some(Value::Sequence(seq)) = map.get(Value::String("depends".into())) {
                    for (idx, item) in seq.iter().enumerate() {
                        let line = dep_lines.get(idx).copied();
                        if let Some(entry) = parse_dep_entry(item, line) {
                            doc.depends.push(entry);
                        }
                    }
                }

                let ctx_lines = find_list_item_lines(&fm_lines, "context");
                for (idx, s) in get_string_list(&map, "context").into_iter().enumerate() {
                    doc.context.push((s, ctx_lines.get(idx).copied()));
                }

                let sat_lines = find_list_item_lines(&fm_lines, "satisfies");
                for (idx, s) in get_string_list(&map, "satisfies").into_iter().enumerate() {
                    doc.satisfies.push((s, sat_lines.get(idx).copied()));
                }

                if doc
                    .doc_type
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("DEVIATION"))
                {
                    doc.deviations = parse_deviation_rows(&doc.body, doc.body_start_line);
                }
            }
            Ok(Value::Null) => {
                // Empty YAML frontmatter (`---\n---`) is valid YAML but not a mapping with required fields.
                doc.frontmatter_error =
                    Some("frontmatter is empty (expected a YAML mapping)".into());
            }
            Ok(_) => {
                doc.frontmatter_error = Some("frontmatter is not a YAML mapping".into());
            }
            Err(err) => {
                doc.frontmatter_error = Some(format!("invalid YAML frontmatter: {err}"));
            }
        }

        doc
    }

    pub fn effective_lifecycle(&self) -> Lifecycle {
        if let Some(ref lc) = self.lifecycle_raw {
            if lc.eq_ignore_ascii_case("ephemeral") {
                return Lifecycle::Ephemeral;
            }
            if lc.eq_ignore_ascii_case("permanent") {
                return Lifecycle::Permanent;
            }
        }
        match self.doc_type.as_deref() {
            Some(t)
                if t.eq_ignore_ascii_case("PLAN")
                    || t.eq_ignore_ascii_case("ISSUE")
                    || t.eq_ignore_ascii_case("RFC") =>
            {
                Lifecycle::Ephemeral
            }
            _ => Lifecycle::Permanent,
        }
    }

    pub fn size_budget(&self) -> Option<usize> {
        match self.scope.as_deref() {
            Some("root") => Some(1000),
            Some("L0") => Some(2000),
            Some("L1") => Some(3000),
            Some("L2") | Some("L3") => Some(4000),
            _ => None,
        }
    }
}

fn get_string(map: &serde_yaml::Mapping, key: &str) -> Option<String> {
    map.get(Value::String(key.into())).and_then(|v| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    })
}

fn get_string_list(map: &serde_yaml::Mapping, key: &str) -> Vec<String> {
    match map.get(Value::String(key.into())) {
        Some(Value::Sequence(seq)) => seq
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_dep_entry(item: &Value, line: Option<usize>) -> Option<DepEntry> {
    match item {
        Value::String(s) => {
            let caps = SHORTHAND_RE.captures(s.trim())?;
            Some(DepEntry {
                path: normalize_spec_path(&caps[1]),
                section: caps.get(2).map(|m| m.as_str().to_string()),
                local: None,
                seen: caps.get(3).map(|m| m.as_str().to_lowercase()),
                line,
            })
        }
        Value::Mapping(m) => {
            let path = normalize_spec_path(&get_string(m, "path")?);
            Some(DepEntry {
                path,
                section: get_string(m, "section"),
                local: get_string(m, "local"),
                seen: get_string(m, "seen").map(|s| s.to_lowercase()),
                line,
            })
        }
        _ => None,
    }
}

/// Find 1-based file line numbers of sequence items (`- ...`) under a top-level YAML key.
/// Line 1 of the file is `---`, so frontmatter line index `i` is file line `i + 2`.
fn find_list_item_lines(fm_lines: &[&str], key: &str) -> Vec<usize> {
    let prefix = format!("{key}:");
    let mut in_key = false;
    let mut item_indent: Option<usize> = None;
    let mut result = Vec::new();

    for (idx, line) in fm_lines.iter().enumerate() {
        let trimmed_start = line.trim_start();
        let indent = line.len() - trimmed_start.len();

        if !in_key {
            if indent == 0 && trimmed_start.starts_with(&prefix) {
                in_key = true;
            }
            continue;
        }

        if trimmed_start.is_empty() || trimmed_start.starts_with('#') {
            continue;
        }
        // A new top-level key ends this block.
        if indent == 0 && !trimmed_start.starts_with('-') {
            break;
        }

        if trimmed_start.starts_with("- ") || trimmed_start == "-" {
            match item_indent {
                None => {
                    item_indent = Some(indent);
                    result.push(idx + 2);
                }
                Some(expected) if indent == expected => {
                    result.push(idx + 2);
                }
                _ => {}
            }
        }
    }
    result
}

/// Parse deviation table rows (`| Ref | Spec says | Reality | Rationale | [Disposition] |`)
/// outside fenced code blocks.
fn parse_deviation_rows(body: &str, body_start_line: usize) -> Vec<DeviationRow> {
    let fence_re = Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").unwrap();
    let lines: Vec<&str> = body.split('\n').collect();
    let mut fence: Option<String> = None;
    let mut rows = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if let Some(ref open) = fence {
            if let Some(caps) = fence_re.captures(line) {
                let mark = &caps[1];
                if mark.as_bytes()[0] == open.as_bytes()[0]
                    && mark.len() >= open.len()
                    && caps[2].trim().is_empty()
                {
                    fence = None;
                }
            }
            i += 1;
            continue;
        }
        if let Some(caps) = fence_re.captures(line) {
            fence = Some(caps[1].to_string());
            i += 1;
            continue;
        }

        // Detect a table header whose first cell is `Ref` and has `Spec says` / `Reality` / `Rationale`.
        let trimmed = line.trim();
        if trimmed.starts_with('|') {
            let headers: Vec<String> = split_table_cells(trimmed)
                .into_iter()
                .map(|c| c.to_lowercase())
                .collect();
            let ref_col = headers.iter().position(|h| h == "ref");
            let spec_col = headers.iter().position(|h| h == "spec says");
            let real_col = headers.iter().position(|h| h == "reality");
            let rat_col = headers.iter().position(|h| h == "rationale");
            let disp_col = headers.iter().position(|h| h == "disposition");
            let is_dev_table = ref_col.is_some() && spec_col.is_some() && real_col.is_some();

            if is_dev_table && i + 1 < lines.len() && lines[i + 1].trim().starts_with('|') {
                let r_idx = ref_col.unwrap();
                i += 2; // skip header and separator
                while i < lines.len() {
                    let row_line = lines[i].trim();
                    if !row_line.starts_with('|') {
                        break;
                    }
                    let cells = split_table_cells(row_line);
                    if let Some(ref_val) = cells.get(r_idx) {
                        let cleaned_ref = ref_val.trim().trim_matches('`').to_string();
                        if !cleaned_ref.is_empty() {
                            let cell_at = |opt: Option<usize>| {
                                opt.and_then(|idx| cells.get(idx))
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_default()
                            };
                            let disp = disp_col
                                .and_then(|d| cells.get(d))
                                .map(|s| s.trim().trim_matches('`').to_string())
                                .filter(|s| !s.is_empty());
                            rows.push(DeviationRow {
                                reference: cleaned_ref,
                                spec_says: cell_at(spec_col),
                                reality: cell_at(real_col),
                                rationale: cell_at(rat_col),
                                disposition: disp,
                                line: body_start_line + i,
                            });
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }
        i += 1;
    }

    rows
}

fn split_table_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

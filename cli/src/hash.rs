use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::LazyLock;

static FENCE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").expect("valid fence regex"));
static HEADING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ {0,3}(#{1,6})(?:[ \t].*?)?(?:\{\s*#([A-Za-z0-9_-]+)\s*\})?[ \t]*$")
        .expect("valid heading regex")
});
static ROW_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\|\s*([A-Za-z0-9_-]+)\s*\|\s*(MUST|SHOULD|MAY)\s*\|(.*)")
        .expect("valid assertion row regex")
});

/// Split result of a Markdown document.
#[derive(Debug, Clone)]
pub struct SplitDoc {
    pub has_frontmatter: bool,
    pub frontmatter: String,
    pub body: String,
    /// 1-based line number in the original file where `body` starts.
    pub body_start_line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdKind {
    Heading { level: usize },
    Assertion { severity: String, text: String },
}

#[derive(Debug, Clone)]
pub struct IdOccurrence {
    pub id: String,
    /// 0-based line index within `body`.
    pub body_line: usize,
    pub kind: IdKind,
}

/// Convert CRLF and bare CR line endings to LF.
pub fn lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Split YAML frontmatter delimited by `---` on line 1 and the next exact `---` line.
/// Matches `docs/files/L3-files-hashing#reference-implementation`.
pub fn split_frontmatter(raw: &str) -> SplitDoc {
    let text = lf(raw);
    if let Some(rest) = text.strip_prefix("---\n") {
        // Case 1: empty frontmatter immediately followed by closing `---\n` or `---` at EOF.
        if let Some(body) = rest.strip_prefix("---\n") {
            return SplitDoc {
                has_frontmatter: true,
                frontmatter: String::new(),
                body: body.to_string(),
                body_start_line: 3,
            };
        }
        if rest == "---" {
            return SplitDoc {
                has_frontmatter: true,
                frontmatter: String::new(),
                body: String::new(),
                body_start_line: 3,
            };
        }
        // Case 2: non-empty frontmatter closed by `\n---\n`.
        if let Some(end) = text[3..].find("\n---\n") {
            let abs_end = 3 + end;
            let fm = &text[4..abs_end];
            let body = &text[abs_end + 5..];
            let fm_lines = fm.matches('\n').count() + 1;
            return SplitDoc {
                has_frontmatter: true,
                frontmatter: fm.to_string(),
                body: body.to_string(),
                body_start_line: fm_lines + 3,
            };
        }
        // Case 3: closing `\n---` at EOF with no trailing newline.
        if text.ends_with("\n---") {
            let fm = &text[4..text.len() - 4];
            let fm_lines = fm.matches('\n').count() + 1;
            return SplitDoc {
                has_frontmatter: true,
                frontmatter: fm.to_string(),
                body: String::new(),
                body_start_line: fm_lines + 3,
            };
        }
    }
    SplitDoc {
        has_frontmatter: false,
        frontmatter: String::new(),
        body: text,
        body_start_line: 1,
    }
}

/// Normalize text before hashing:
/// - LF line endings
/// - Strip trailing ASCII space and tab from every line (preserve NBSP etc.)
/// - Collapse blank-line runs to one, drop leading and trailing blank lines
/// - End with a single LF
pub fn normalize(text: &str) -> String {
    let lf_text = lf(text);
    let mut out: Vec<&str> = Vec::new();
    for line in lf_text.split('\n') {
        let trimmed = line.trim_end_matches([' ', '\t']);
        if trimmed.is_empty() && (out.is_empty() || out.last().is_some_and(|l| l.is_empty())) {
            continue;
        }
        out.push(trimmed);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    let mut joined = out.join("\n");
    joined.push('\n');
    joined
}

/// First 12 lowercase hex digits of SHA-256 of normalized UTF-8 text.
pub fn content_hash(text: &str) -> String {
    let normalized = normalize(text);
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(12);
    for byte in &digest[..6] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Approximate token size: UTF-8 byte count divided by 4, rounded up.
pub fn token_size(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// Check if a line closes the active CommonMark fence.
fn closes_fence(line: &str, open_fence: &str) -> bool {
    if let Some(caps) = FENCE_RE.captures(line) {
        let mark = caps.get(1).map_or("", |m| m.as_str());
        let trailing = caps.get(2).map_or("", |m| m.as_str());
        mark.as_bytes()[0] == open_fence.as_bytes()[0]
            && mark.len() >= open_fence.len()
            && trailing.trim().is_empty()
    } else {
        false
    }
}

/// Scan all explicit `{#id}` heading anchors and assertion rows in `body`, ignoring fenced code.
pub fn scan_ids(body: &str) -> Vec<IdOccurrence> {
    let lf_body = lf(body);
    let lines: Vec<&str> = lf_body.split('\n').collect();
    let mut fence: Option<String> = None;
    let mut occurrences = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        if let Some(ref open) = fence {
            if closes_fence(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(caps) = FENCE_RE.captures(line) {
            fence = Some(caps[1].to_string());
            continue;
        }
        if let Some(caps) = HEADING_RE.captures(line) {
            if let Some(id_match) = caps.get(2) {
                occurrences.push(IdOccurrence {
                    id: id_match.as_str().to_string(),
                    body_line: i,
                    kind: IdKind::Heading {
                        level: caps[1].len(),
                    },
                });
            }
        }
        if let Some(caps) = ROW_RE.captures(line) {
            let id = caps[1].to_string();
            let sev = caps[2].to_string();
            let rest = caps.get(3).map_or("", |m| m.as_str());
            let stmt = rest
                .split('|')
                .next()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            occurrences.push(IdOccurrence {
                id,
                body_line: i,
                kind: IdKind::Assertion {
                    severity: sev,
                    text: stmt,
                },
            });
        }
    }
    occurrences
}

/// Return duplicate IDs in `body` with their 0-based body line indices.
pub fn duplicate_ids(body: &str) -> Vec<(String, Vec<usize>)> {
    let mut seen: HashMap<String, Vec<usize>> = HashMap::new();
    for occ in scan_ids(body) {
        seen.entry(occ.id).or_default().push(occ.body_line);
    }
    let mut dups: Vec<(String, Vec<usize>)> = seen
        .into_iter()
        .filter(|(_, lines)| lines.len() > 1)
        .collect();
    dups.sort_by(|a, b| a.1[0].cmp(&b.1[0]).then_with(|| a.0.cmp(&b.0)));
    dups
}

/// Extract text of the section anchored `{#ident}` or the assertion row with ID `ident`.
/// Returns `None` if `ident` matches 0 or more than 1 heading/row.
pub fn extract(body: &str, ident: &str) -> Option<String> {
    let lf_body = lf(body);
    let lines: Vec<&str> = lf_body.split('\n').collect();
    let mut fence: Option<String> = None;
    let mut hits: Vec<(usize, Option<usize>)> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        if let Some(ref open) = fence {
            if closes_fence(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(caps) = FENCE_RE.captures(line) {
            fence = Some(caps[1].to_string());
            continue;
        }
        if let Some(caps) = HEADING_RE.captures(line) {
            if caps.get(2).is_some_and(|m| m.as_str() == ident) {
                hits.push((i, Some(caps[1].len())));
            }
        }
        if let Some(caps) = ROW_RE.captures(line) {
            if &caps[1] == ident {
                hits.push((i, None));
            }
        }
    }

    if hits.len() != 1 {
        return None;
    }

    let (start, level) = hits[0];
    let Some(level) = level else {
        return Some(lines[start].to_string());
    };

    fence = None;
    for i in (start + 1)..lines.len() {
        let line = lines[i];
        if let Some(ref open) = fence {
            if closes_fence(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(caps) = FENCE_RE.captures(line) {
            fence = Some(caps[1].to_string());
            continue;
        }
        if let Some(caps) = HEADING_RE.captures(line) {
            if caps[1].len() <= level {
                return Some(lines[start..i].join("\n"));
            }
        }
    }
    Some(lines[start..].join("\n"))
}

/// Return whether `ident` (heading or assertion) sits inside the section anchored `{#section_id}`.
pub fn id_within_section(body: &str, ident: &str, section_id: &str) -> bool {
    if ident == section_id {
        return true;
    }
    let Some(section_text) = extract(body, section_id) else {
        return false;
    };
    extract(&section_text, ident).is_some()
}

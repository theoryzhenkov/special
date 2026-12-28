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

static REGION_START_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[ \t]*(?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:start[ \t]+([A-Za-z0-9_-]+)[ \t]*(?:\*/|-->)?[ \t]*$",
    )
    .expect("valid region start regex")
});

static REGION_END_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[ \t]*(?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:end(?:[ \t]+([A-Za-z0-9_-]+))?[ \t]*(?:\*/|-->)?[ \t]*$",
    )
    .expect("valid region end regex")
});

/// Matches an inline `@special: <target>[@[<hash>]]` directive inside any recognized comment.
/// Captures:
/// - 1: comment opener + `@special:` + whitespace + target (everything before optional `@seen`)
/// - 2: target string (no `@`)
/// - 3: `@` + optional hash (present iff tracked)
/// - 4: optional 12-hex (or any hex) hash after `@`
pub static INLINE_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"((?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:[ \t]+([^\s@*]+?))(@([0-9a-fA-F]*))?(?:[ \t]|$|\*/|-->)",
    )
    .expect("valid inline link regex")
});

/// Strips `@seen` (`@` or `@<12-hex>`) from `@special:` directives without consuming trailing text.
static INLINE_LINK_SEEN_STRIP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"((?://+|#+|--|/\*+|<!--|;|%)[ \t]*@special:[ \t]+[^\s@*]+?)@(?:[0-9a-f]{12})?([ \t]|$|\*/|-->)",
    )
    .expect("valid inline link seen strip regex")
});

#[derive(Debug, Clone)]
pub struct FrontmatterSplit {
    pub has_frontmatter: bool,
    pub frontmatter: String,
    pub body: String,
    /// 1-based line number where `body` starts in the original file.
    pub body_start_line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorKind {
    Heading,
    Region,
}

impl AnchorKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AnchorKind::Heading => "heading",
            AnchorKind::Region => "region",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractedSection {
    pub id: String,
    pub kind: AnchorKind,
    /// 1-based line number in the original file.
    pub line: usize,
    pub text: String,
    pub hash: String,
    pub tokens: usize,
}

#[derive(Debug, Clone)]
pub struct InlineLinkMatch {
    /// 1-based line number in the original file.
    pub line: usize,
    /// Raw target before normalization (no `@seen`).
    pub raw_target: String,
    /// True if `@` or `@<hash>` was present.
    pub tracked: bool,
    /// Explicit lowercase hash if present (non-empty after `@`).
    pub seen: Option<String>,
    /// Enclosing `@special:start <id>` region, if any.
    pub enclosing_region: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SyntaxIssue {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub sections: Vec<ExtractedSection>,
    pub duplicate_ids: Vec<(String, usize)>,
    pub inline_links: Vec<InlineLinkMatch>,
    pub syntax_issues: Vec<SyntaxIssue>,
}

/// Convert CRLF and CR line endings to LF.
pub fn lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Split YAML frontmatter from a Markdown document.
pub fn split_frontmatter(text: &str) -> FrontmatterSplit {
    let norm = lf(text);
    if let Some(rest) = norm.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            let fm = rest[..end].to_string();
            let body = rest[end + 5..].to_string();
            let fm_lines = if fm.is_empty() {
                0
            } else {
                fm.bytes().filter(|&b| b == b'\n').count() + 1
            };
            // line 1 is opening `---`, fm_lines of YAML, 1 line for closing `---`
            return FrontmatterSplit {
                has_frontmatter: true,
                frontmatter: fm,
                body,
                body_start_line: fm_lines + 3,
            };
        }
        if rest == "---" {
            return FrontmatterSplit {
                has_frontmatter: true,
                frontmatter: String::new(),
                body: String::new(),
                body_start_line: 3,
            };
        }
        if let Some(stripped) = rest.strip_suffix("\n---") {
            let fm = stripped.to_string();
            let fm_lines = fm.bytes().filter(|&b| b == b'\n').count() + 1;
            return FrontmatterSplit {
                has_frontmatter: true,
                frontmatter: fm,
                body: String::new(),
                body_start_line: fm_lines + 3,
            };
        }
    }
    FrontmatterSplit {
        has_frontmatter: false,
        frontmatter: String::new(),
        body: norm,
        body_start_line: 1,
    }
}

/// Whether a frontmatter line after `key:` ends that key's block list. YAML allows the `-` of a
/// list item at the same column as its key, so an unindented item continues the list.
pub fn ends_yaml_list(line: &str) -> bool {
    let is_item = line == "-" || line.starts_with("- ");
    !line.is_empty() && !is_item && !line.starts_with([' ', '\t', '#'])
}

/// Strip `@seen` suffixes from `@special:` link directives so `review` never changes hashes.
pub fn strip_inline_seen(text: &str) -> String {
    let norm = lf(text);
    norm.split('\n')
        .map(|line| {
            INLINE_LINK_SEEN_STRIP_RE
                .replace_all(line, "$1$2")
                .into_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalize text per `docs/L2-hashing#procedure`.
pub fn normalize(text: &str) -> String {
    let stripped = strip_inline_seen(text);
    let mut out: Vec<&str> = Vec::new();
    for line in stripped.split('\n') {
        let trimmed = line.trim_end_matches([' ', '\t']);
        if trimmed.is_empty() && (out.is_empty() || out.last().is_some_and(|l| l.is_empty())) {
            continue;
        }
        out.push(trimmed);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    let mut result = out.join("\n");
    result.push('\n');
    result
}

/// First 12 lowercase hex digits of SHA-256 of normalized UTF-8 bytes.
pub fn content_hash(text: &str) -> String {
    let norm = normalize(text);
    let digest = Sha256::digest(norm.as_bytes());
    let mut hex = String::with_capacity(12);
    for b in &digest[..6] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Approximate token size: `ceil(utf8_bytes / 4)`.
pub fn approx_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// Scan a file body (or whole code file) for headings (Markdown only), `@special:start`/`end`
/// regions, `@special:` inline links, duplicate IDs, and unclosed/mismatched region markers.
pub fn scan_text(text: &str, is_markdown: bool, start_line: usize) -> ScanResult {
    let norm = lf(text);
    let lines: Vec<&str> = norm.split('\n').collect();

    let mut fence: Option<(char, usize)> = None;
    let mut stack: Vec<(String, usize)> = Vec::new(); // (id, 0-based line index)
    let mut raw_entries: Vec<(String, AnchorKind, usize, usize, usize)> = Vec::new();
    // tuple: (id, kind, 0-based start line, 0-based end_or_level, 1-based display line)
    let mut inline_links = Vec::new();
    let mut syntax_issues = Vec::new();

    for (i, &line) in lines.iter().enumerate() {
        let line_no = start_line + i;

        if is_markdown {
            if let Some((fch, flen)) = fence {
                if let Some(caps) = FENCE_RE.captures(line) {
                    let marker = &caps[1];
                    let rest = caps[2].trim();
                    if marker.starts_with(fch) && marker.len() >= flen && rest.is_empty() {
                        fence = None;
                    }
                }
                continue;
            }
            if let Some(caps) = FENCE_RE.captures(line) {
                let marker = &caps[1];
                if let Some(ch) = marker.chars().next() {
                    fence = Some((ch, marker.len()));
                }
                continue;
            }
            if let Some(caps) = HEADING_RE.captures(line)
                && let Some(id_m) = caps.get(2)
            {
                let level = caps[1].len();
                raw_entries.push((
                    id_m.as_str().to_string(),
                    AnchorKind::Heading,
                    i,
                    level,
                    line_no,
                ));
            }
        }

        if let Some(caps) = REGION_START_RE.captures(line) {
            stack.push((caps[1].to_string(), i));
            continue;
        }

        if let Some(caps) = REGION_END_RE.captures(line) {
            let end_id = caps.get(1).map(|m| m.as_str());
            match stack.pop() {
                None => {
                    syntax_issues.push(SyntaxIssue {
                        line: line_no,
                        message: match end_id {
                            Some(id) => format!("unmatched @special:end {id} with no open region"),
                            None => "unmatched @special:end with no open region".to_string(),
                        },
                    });
                }
                Some((open_id, start_idx)) => {
                    if let Some(given) = end_id
                        && given != open_id
                    {
                        syntax_issues.push(SyntaxIssue {
                            line: line_no,
                            message: format!(
                                "mismatched @special:end {given} (expected {open_id})"
                            ),
                        });
                    } else {
                        raw_entries.push((
                            open_id,
                            AnchorKind::Region,
                            start_idx + 1,
                            i,
                            start_line + start_idx,
                        ));
                    }
                }
            }
            continue;
        }

        // Inline `@special:` link directives (code files, or HTML comments in Markdown).
        if !is_markdown || line.contains("<!--") {
            for caps in INLINE_LINK_RE.captures_iter(line) {
                let raw_target = caps[2].to_string();
                let tracked = caps.get(3).is_some();
                let seen = caps
                    .get(4)
                    .map(|m| m.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_lowercase());
                let enclosing_region = stack.last().map(|(id, _)| id.clone());
                inline_links.push(InlineLinkMatch {
                    line: line_no,
                    raw_target,
                    tracked,
                    seen,
                    enclosing_region,
                });
            }
        }
    }

    for (open_id, start_idx) in stack {
        syntax_issues.push(SyntaxIssue {
            line: start_line + start_idx,
            message: format!("unclosed @special:start {open_id}"),
        });
    }

    // Count IDs to detect duplicates.
    let mut id_counts: HashMap<&str, usize> = HashMap::new();
    for (id, ..) in &raw_entries {
        *id_counts.entry(id.as_str()).or_insert(0) += 1;
    }

    let mut duplicate_ids = Vec::new();
    let mut seen_dups: HashMap<String, usize> = HashMap::new();
    let mut sections = Vec::new();

    for (id, kind, start, param, line_no) in &raw_entries {
        let count = id_counts.get(id.as_str()).copied().unwrap_or(0);
        if count > 1 {
            let entry = seen_dups.entry(id.clone()).or_insert(0);
            *entry += 1;
            if *entry >= 2 {
                duplicate_ids.push((id.clone(), *line_no));
            }
            continue;
        }

        let extracted = match kind {
            AnchorKind::Region => lines[*start..*param].join("\n"),
            AnchorKind::Heading => extract_heading_slice(&lines, *start, *param),
        };
        let hash = content_hash(&extracted);
        let tokens = approx_tokens(&extracted);
        sections.push(ExtractedSection {
            id: id.clone(),
            kind: kind.clone(),
            line: *line_no,
            text: extracted,
            hash,
            tokens,
        });
    }

    ScanResult {
        sections,
        duplicate_ids,
        inline_links,
        syntax_issues,
    }
}

fn extract_heading_slice(lines: &[&str], start: usize, level: usize) -> String {
    let mut fence: Option<(char, usize)> = None;
    for (i, &line) in lines.iter().enumerate().skip(start + 1) {
        if let Some((fch, flen)) = fence {
            if let Some(caps) = FENCE_RE.captures(line) {
                let marker = &caps[1];
                let rest = caps[2].trim();
                if marker.starts_with(fch) && marker.len() >= flen && rest.is_empty() {
                    fence = None;
                }
            }
            continue;
        }
        if let Some(caps) = FENCE_RE.captures(line) {
            let marker = &caps[1];
            if let Some(ch) = marker.chars().next() {
                fence = Some((ch, marker.len()));
            }
            continue;
        }
        if let Some(caps) = HEADING_RE.captures(line)
            && caps[1].len() <= level
        {
            return lines[start..i].join("\n");
        }
    }
    lines[start..].join("\n")
}

/// Extract a single target section/region by ID, returning `None` if missing or duplicated.
pub fn extract(text: &str, ident: &str, is_markdown: bool) -> Option<String> {
    let scan = scan_text(text, is_markdown, 1);
    scan.sections
        .into_iter()
        .find(|s| s.id == ident)
        .map(|s| s.text)
}

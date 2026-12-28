use crate::config::normalize_path;
use crate::graph::Graph;
use crate::model::{NodeKind, Target};
use crate::vcs::{self, DiffOutcome};
use serde::Serialize;
use serde_json::Value as JsonValue;
use std::collections::HashSet;

pub const RULE_DANGLING_LINK: &str = "dangling-link";
pub const RULE_STALE_LINK: &str = "stale-link";
pub const RULE_DUPLICATE_ID: &str = "duplicate-id";
pub const RULE_INVALID_SYNTAX: &str = "invalid-syntax";
pub const RULE_MISSING_FIELD: &str = "missing-field";
pub const RULE_INVALID_FIELD: &str = "invalid-field";
pub const RULE_FILENAME_PREFIX: &str = "filename-prefix";
pub const RULE_SIZE_BUDGET: &str = "size-budget";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub message: String,
    pub diff: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub paths: Vec<String>,
    pub ignore_rules: Vec<String>,
    pub no_ephemeral: bool,
    pub diff: bool,
}

pub fn run_check(graph: &mut Graph, opts: &CheckOptions) -> Vec<Finding> {
    let mut ignored: HashSet<String> = graph.config.ignore_rules.iter().cloned().collect();
    for r in &opts.ignore_rules {
        ignored.insert(r.clone());
    }

    let path_filters: Vec<String> = opts.paths.iter().map(|p| normalize_path(p)).collect();
    let node_paths: Vec<String> = graph.nodes.keys().cloned().collect();
    let fields_cfg = graph.config.fields.clone();

    let mut findings = Vec::new();

    for path in node_paths {
        let Some(node) = graph.nodes.get(&path).cloned() else {
            continue;
        };

        if opts.no_ephemeral && node.ephemeral {
            continue;
        }
        if !path_filters.is_empty() && !matches_any_path(&node.path, &path_filters) {
            continue;
        }

        // 1. Core: syntax issues (malformed YAML frontmatter, unclosed/mismatched regions).
        for issue in &node.syntax_issues {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_INVALID_SYNTAX.to_string(),
                    severity: Severity::Error,
                    file: node.path.clone(),
                    line: Some(issue.line),
                    source: None,
                    target: None,
                    message: issue.message.clone(),
                    diff: None,
                },
            );
        }

        // 2. Core: duplicate IDs in one file.
        for (dup_id, line) in &node.duplicate_ids {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_DUPLICATE_ID.to_string(),
                    severity: Severity::Error,
                    file: node.path.clone(),
                    line: Some(*line),
                    source: None,
                    target: Some(format!("{}#{dup_id}", node.path)),
                    message: format!("duplicate anchor or region ID `{dup_id}`"),
                    diff: None,
                },
            );
        }

        // 3. Core: dangling links and stale links.
        for link in &node.links {
            let source_addr = match &link.local {
                Some(loc) => Some(format!("{}#{loc}", node.path)),
                None => Some(node.path.clone()),
            };

            // Verify `local` exists in this file (when specified in frontmatter).
            if let Some(loc) = &link.local
                && !node.sections.iter().any(|s| s.id == *loc)
            {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_DANGLING_LINK.to_string(),
                        severity: Severity::Error,
                        file: node.path.clone(),
                        line: Some(link.line),
                        source: source_addr.clone(),
                        target: Some(format!("{}#{loc}", node.path)),
                        message: format!("local section `{loc}` not found in `{}`", node.path),
                        diff: None,
                    },
                );
            }

            let target_disp = link.target.display();
            match graph.resolve_target(&link.target) {
                None => {
                    push_finding(
                        &mut findings,
                        &ignored,
                        Finding {
                            rule: RULE_DANGLING_LINK.to_string(),
                            severity: Severity::Error,
                            file: node.path.clone(),
                            line: Some(link.line),
                            source: source_addr,
                            target: Some(target_disp.clone()),
                            message: format!("dangling link target `{target_disp}`"),
                            diff: None,
                        },
                    );
                }
                Some(resolved) => {
                    let is_stale = match &link.seen {
                        Some(s) => s != &resolved.hash,
                        None => link.tracked,
                    };
                    if is_stale {
                        let msg = match &link.seen {
                            Some(s) => format!("stale: seen {s}, now {}", resolved.hash),
                            None => format!("stale: never reviewed, now {}", resolved.hash),
                        };
                        let diff_text = if opts.diff {
                            match vcs::diff_since_seen(
                                &graph.root,
                                &resolved.disk_path,
                                &link.target,
                                resolved.is_markdown,
                                link.seen.as_deref(),
                                &resolved.text,
                            ) {
                                DiffOutcome::Diff { unified, .. } => Some(unified),
                                DiffOutcome::Unavailable(reason) => {
                                    Some(format!("[diff unavailable: {reason}]"))
                                }
                            }
                        } else {
                            None
                        };
                        push_finding(
                            &mut findings,
                            &ignored,
                            Finding {
                                rule: RULE_STALE_LINK.to_string(),
                                severity: Severity::Error,
                                file: node.path.clone(),
                                line: Some(link.line),
                                source: source_addr,
                                target: Some(target_disp),
                                message: msg,
                                diff: diff_text,
                            },
                        );
                    }
                }
            }
        }

        // 4. Profile checks (apply to Markdown doc nodes only).
        if node.kind == NodeKind::Doc {
            let file_stem = node
                .disk_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let stem_without_eph = file_stem.strip_prefix("EPH-").unwrap_or(file_stem);

            for (field_name, def) in &fields_cfg {
                let val_str = node.meta.get(field_name).and_then(json_scalar_to_string);

                match val_str {
                    None => {
                        if def.required {
                            push_finding(
                                &mut findings,
                                &ignored,
                                Finding {
                                    rule: RULE_MISSING_FIELD.to_string(),
                                    severity: Severity::Error,
                                    file: node.path.clone(),
                                    line: Some(1),
                                    source: None,
                                    target: None,
                                    message: format!("missing required field `{field_name}`"),
                                    diff: None,
                                },
                            );
                        }
                    }
                    Some(v) => {
                        if let Some(allowed) = &def.values
                            && !allowed.iter().any(|a| a == &v)
                        {
                            push_finding(
                                &mut findings,
                                &ignored,
                                Finding {
                                    rule: RULE_INVALID_FIELD.to_string(),
                                    severity: Severity::Error,
                                    file: node.path.clone(),
                                    line: Some(1),
                                    source: None,
                                    target: None,
                                    message: format!(
                                        "invalid `{field_name}` value `{v}` (allowed: {})",
                                        allowed.join(", ")
                                    ),
                                    diff: None,
                                },
                            );
                        }

                        if def.prefix && !def.prefix_exempt.iter().any(|e| e == &v) {
                            let expected_prefix = format!("{v}-");
                            if !stem_without_eph.starts_with(&expected_prefix) {
                                push_finding(
                                    &mut findings,
                                    &ignored,
                                    Finding {
                                        rule: RULE_FILENAME_PREFIX.to_string(),
                                        severity: Severity::Error,
                                        file: node.path.clone(),
                                        line: Some(1),
                                        source: None,
                                        target: None,
                                        message: format!(
                                            "filename `{file_stem}` must start with `{expected_prefix}` for `{field_name}: {v}`"
                                        ),
                                        diff: None,
                                    },
                                );
                            }
                        }

                        if let Some(&budget) = def.budgets.get(&v)
                            && node.tokens > budget
                        {
                            push_finding(
                                &mut findings,
                                &ignored,
                                Finding {
                                    rule: RULE_SIZE_BUDGET.to_string(),
                                    severity: Severity::Warning,
                                    file: node.path.clone(),
                                    line: None,
                                    source: None,
                                    target: None,
                                    message: format!(
                                        "body size {}t exceeds `{field_name}: {v}` budget of {budget}t",
                                        node.tokens
                                    ),
                                    diff: None,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    findings
}

fn push_finding(findings: &mut Vec<Finding>, ignored: &HashSet<String>, f: Finding) {
    if !ignored.contains(&f.rule) {
        findings.push(f);
    }
}

fn json_scalar_to_string(v: &JsonValue) -> Option<String> {
    match v {
        JsonValue::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        JsonValue::Number(n) => Some(n.to_string()),
        JsonValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub fn matches_any_path(node_path: &str, filters: &[String]) -> bool {
    filters.iter().any(|f| {
        f == "."
            || node_path == f
            || node_path
                .strip_prefix(f.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// Helper to check whether a link targets a given `Target` (file-level matches any section in it).
pub fn link_matches_target(link_target: &Target, query: &Target) -> bool {
    if link_target.path != query.path {
        return false;
    }
    match &query.section {
        None => true,
        Some(qsec) => link_target.section.as_deref() == Some(qsec.as_str()),
    }
}

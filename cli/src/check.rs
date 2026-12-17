use crate::config::normalize_spec_path;
use crate::coverage::CoverageIndex;
use crate::error::CliError;
use crate::hash;
use crate::model::{Lifecycle, SpecDoc, Target};
use crate::project::Project;
use serde::Serialize;
use std::collections::HashSet;

pub const RULE_FRONTMATTER_YAML: &str = "docs/files/L2-files#frontmatter-yaml";
pub const RULE_REQUIRED_FIELDS: &str = "docs/files/L1-files#required-fields";
pub const RULE_SCOPE_PREFIX: &str = "docs/files/L2-files#scope-prefix";
pub const RULE_DANGLING_REF: &str = "docs/files/L1-files#dangling-ref";
pub const RULE_STALENESS: &str = "docs/files/L1-files#staleness-rule";
pub const RULE_ANCHOR_NAMESPACE: &str = "docs/files/L1-files#anchor-namespace";
pub const RULE_NO_PERM_ON_EPH: &str = "docs/files/L1-files-typed#no-permanent-on-ephemeral";
pub const RULE_SATISFIES_EXIST: &str = "docs/files/L1-files-typed#satisfies-ids-exist";
pub const RULE_MUST_COVERAGE: &str = "docs/files/L2-files-assertions#must-coverage";
pub const RULE_NO_REGISTER_STATUS: &str = "docs/L1-divergence#no-register-status";
pub const RULE_DEPENDS_ON_CITED: &str = "docs/L1-divergence#depends-on-cited";
pub const RULE_DISPOSITION_VALUES: &str = "docs/L1-divergence#disposition-values";
pub const RULE_NARROW_DEPENDS: &str = "docs/files/L1-files#narrow-depends";
pub const RULE_SIZE_BUDGET: &str = "docs/L1-documentation-style#size-budget";

const VALID_DISPOSITIONS: &[&str] = &["accepted", "superseded", "reconciled-into-spec"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct CheckOptions {
    pub strict: bool,
    pub no_coverage: bool,
    pub ignore_rules: Vec<String>,
    pub filter_files: Vec<String>,
}

pub fn run_checks(project: &mut Project, opts: &CheckOptions) -> Result<Vec<Finding>, CliError> {
    let mut ignored = HashSet::new();
    for r in &project.config.ignore_rules {
        ignored.insert(r.trim().to_string());
    }
    for r in &opts.ignore_rules {
        ignored.insert(r.trim().to_string());
    }

    let filter_set: HashSet<String> = opts
        .filter_files
        .iter()
        .map(|p| normalize_spec_path(p))
        .collect();

    // Validate explicitly requested filter paths exist.
    for path in &filter_set {
        if !project.docs.contains_key(path) {
            return Err(CliError::MissingTarget(format!(
                "spec file not found in configured paths: {path}"
            )));
        }
    }

    let coverage = if opts.no_coverage
        || is_ignored(RULE_MUST_COVERAGE, &ignored) && is_ignored(RULE_DANGLING_REF, &ignored)
    {
        None
    } else {
        Some(CoverageIndex::scan(project)?)
    };

    let doc_paths: Vec<String> = project.docs.keys().cloned().collect();
    let mut findings: Vec<Finding> = Vec::new();

    for path in &doc_paths {
        let doc = project.docs.get(path).unwrap().clone();

        // 1. frontmatter-yaml
        if !doc.has_frontmatter {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_FRONTMATTER_YAML.into(),
                    severity: Severity::Error,
                    file: doc.path.clone(),
                    line: Some(1),
                    target: None,
                    local: None,
                    message: "frontmatter missing (expected YAML between --- lines)".into(),
                },
            );
            // Still check duplicate anchors in body, skip frontmatter-dependent checks.
            check_duplicate_ids(&doc, &ignored, &mut findings);
            continue;
        }
        if let Some(ref fm_err) = doc.frontmatter_error {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_FRONTMATTER_YAML.into(),
                    severity: Severity::Error,
                    file: doc.path.clone(),
                    line: Some(1),
                    target: None,
                    local: None,
                    message: fm_err.clone(),
                },
            );
            check_duplicate_ids(&doc, &ignored, &mut findings);
            continue;
        }

        // 2. required-fields
        if doc.scope.as_deref().is_none_or(|s| s.trim().is_empty()) {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_REQUIRED_FIELDS.into(),
                    severity: Severity::Error,
                    file: doc.path.clone(),
                    line: Some(1),
                    target: None,
                    local: None,
                    message: "missing required frontmatter field `scope`".into(),
                },
            );
        }
        if doc.summary.as_deref().is_none_or(|s| s.trim().is_empty()) {
            push_finding(
                &mut findings,
                &ignored,
                Finding {
                    rule: RULE_REQUIRED_FIELDS.into(),
                    severity: Severity::Error,
                    file: doc.path.clone(),
                    line: Some(1),
                    target: None,
                    local: None,
                    message: "missing required frontmatter field `summary`".into(),
                },
            );
        }

        // 3. scope-prefix
        if let Some(ref scope) = doc.scope {
            if !scope_matches_filename(scope, &doc.stem, &doc.path, &project.config.root) {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_SCOPE_PREFIX.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: Some(1),
                        target: None,
                        local: None,
                        message: format!(
                            "scope `{scope}` disagrees with filename `{}.md`",
                            doc.stem
                        ),
                    },
                );
            }
        }

        // 4. anchor-namespace (duplicate IDs in file)
        check_duplicate_ids(&doc, &ignored, &mut findings);

        // 5. depends checks: dangling-ref, staleness-rule, no-permanent-on-ephemeral, narrow-depends
        let doc_lifecycle = doc.effective_lifecycle();
        for dep in &doc.depends {
            let target = dep.target();
            let target_disp = dep.target_display();

            // narrow-depends: root index is not a dependency target
            if dep.path == project.config.root {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_NARROW_DEPENDS.into(),
                        severity: Severity::Warning,
                        file: doc.path.clone(),
                        line: dep.line,
                        target: Some(target_disp.clone()),
                        local: dep.local.clone(),
                        message: format!("depends targets root index `{}`", project.config.root),
                    },
                );
            }

            // local anchor must exist in current file
            if let Some(ref local_id) = dep.local {
                if hash::extract(&doc.body, local_id).is_none() {
                    push_finding(
                        &mut findings,
                        &ignored,
                        Finding {
                            rule: RULE_DANGLING_REF.into(),
                            severity: Severity::Error,
                            file: doc.path.clone(),
                            line: dep.line,
                            target: Some(target_disp.clone()),
                            local: Some(local_id.clone()),
                            message: format!(
                                "dangling local anchor `#{local_id}` in `{}`",
                                doc.path
                            ),
                        },
                    );
                }
            }

            // target file & optional section/assertion
            let target_doc = project.get_or_load_doc(&dep.path).cloned();
            let Some(tdoc) = target_doc else {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_DANGLING_REF.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: dep.line,
                        target: Some(target_disp),
                        local: dep.local.clone(),
                        message: format!("dangling dependency: file `{}` not found", dep.path),
                    },
                );
                continue;
            };

            // no-permanent-on-ephemeral
            if doc_lifecycle == Lifecycle::Permanent
                && tdoc.effective_lifecycle() == Lifecycle::Ephemeral
            {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_NO_PERM_ON_EPH.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: dep.line,
                        target: Some(target_disp.clone()),
                        local: dep.local.clone(),
                        message: format!(
                            "permanent file depends on ephemeral file `{}`",
                            tdoc.path
                        ),
                    },
                );
            }

            let resolved_text = match &target.section {
                None => Some(tdoc.body.clone()),
                Some(sec) => hash::extract(&tdoc.body, sec),
            };

            let Some(text) = resolved_text else {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_DANGLING_REF.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: dep.line,
                        target: Some(target_disp),
                        local: dep.local.clone(),
                        message: format!(
                            "dangling dependency: anchor or assertion `{}` not found (or ambiguous)",
                            target.display()
                        ),
                    },
                );
                continue;
            };

            let current_hash = hash::content_hash(&text);
            match &dep.seen {
                None => {
                    push_finding(
                        &mut findings,
                        &ignored,
                        Finding {
                            rule: RULE_STALENESS.into(),
                            severity: Severity::Error,
                            file: doc.path.clone(),
                            line: dep.line,
                            target: Some(target_disp),
                            local: dep.local.clone(),
                            message: format!("stale: seen missing, now {current_hash}"),
                        },
                    );
                }
                Some(seen) if seen != &current_hash => {
                    push_finding(
                        &mut findings,
                        &ignored,
                        Finding {
                            rule: RULE_STALENESS.into(),
                            severity: Severity::Error,
                            file: doc.path.clone(),
                            line: dep.line,
                            target: Some(target_disp),
                            local: dep.local.clone(),
                            message: format!("stale: seen {seen}, now {current_hash}"),
                        },
                    );
                }
                Some(_) => {}
            }
        }

        // 6. context dangling-ref
        for (raw_ctx, line) in &doc.context {
            let Some(target) = Target::parse(raw_ctx) else {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_DANGLING_REF.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: *line,
                        target: Some(raw_ctx.clone()),
                        local: None,
                        message: format!("invalid context target `{raw_ctx}`"),
                    },
                );
                continue;
            };
            if project.resolve_target_text(&target).is_none() {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_DANGLING_REF.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: *line,
                        target: Some(target.display()),
                        local: None,
                        message: format!("dangling context reference `{}`", target.display()),
                    },
                );
            }
        }

        // 7. satisfies-ids-exist
        for (raw_sat, line) in &doc.satisfies {
            let Some(target) = Target::parse(raw_sat) else {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_SATISFIES_EXIST.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: *line,
                        target: Some(raw_sat.clone()),
                        local: None,
                        message: format!("invalid satisfies entry `{raw_sat}` (expected path#id)"),
                    },
                );
                continue;
            };
            let Some(ref id) = target.section else {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_SATISFIES_EXIST.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: *line,
                        target: Some(raw_sat.clone()),
                        local: None,
                        message: format!(
                            "satisfies entry `{raw_sat}` must name an assertion `#id`"
                        ),
                    },
                );
                continue;
            };
            let exists = project
                .get_or_load_doc(&target.path)
                .is_some_and(|tdoc| tdoc.assertions.iter().any(|a| a.id == *id));
            if !exists {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_SATISFIES_EXIST.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: *line,
                        target: Some(target.display()),
                        local: None,
                        message: format!("satisfies assertion `{}` not found", target.display()),
                    },
                );
            }
        }

        // 8. DEVIATION register checks
        if doc
            .doc_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("DEVIATION"))
        {
            if doc.status.is_some() {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_NO_REGISTER_STATUS.into(),
                        severity: Severity::Error,
                        file: doc.path.clone(),
                        line: Some(1),
                        target: None,
                        local: None,
                        message: "DEVIATION register must not declare `status`".into(),
                    },
                );
            }

            for row in &doc.deviations {
                if let Some(ref disp) = row.disposition {
                    if !VALID_DISPOSITIONS.contains(&disp.as_str()) {
                        push_finding(
                            &mut findings,
                            &ignored,
                            Finding {
                                rule: RULE_DISPOSITION_VALUES.into(),
                                severity: Severity::Error,
                                file: doc.path.clone(),
                                line: Some(row.line),
                                target: Some(row.reference.clone()),
                                local: None,
                                message: format!(
                                    "invalid disposition `{disp}` (expected accepted, superseded, or reconciled-into-spec)"
                                ),
                            },
                        );
                    }
                }

                if let Some(ref_target) = Target::parse(&row.reference) {
                    let covered = deviation_ref_covered(project, &doc, &ref_target);
                    if !covered {
                        push_finding(
                            &mut findings,
                            &ignored,
                            Finding {
                                rule: RULE_DEPENDS_ON_CITED.into(),
                                severity: Severity::Error,
                                file: doc.path.clone(),
                                line: Some(row.line),
                                target: Some(ref_target.display()),
                                local: None,
                                message: format!(
                                    "cited deviation Ref `{}` is not covered by `depends`",
                                    ref_target.display()
                                ),
                            },
                        );
                    }
                }
            }
        }

        // 9. must-coverage
        if let Some(ref cov) = coverage {
            if !opts.no_coverage {
                for a in &doc.assertions {
                    if a.severity == "MUST" && cov.links_for(&doc.path, &a.id).is_empty() {
                        push_finding(
                            &mut findings,
                            &ignored,
                            Finding {
                                rule: RULE_MUST_COVERAGE.into(),
                                severity: Severity::Error,
                                file: doc.path.clone(),
                                line: Some(a.line),
                                target: Some(format!("{}#{}", doc.path, a.id)),
                                local: None,
                                message: format!(
                                    "MUST assertion `{}#{}` has no linked test",
                                    doc.path, a.id
                                ),
                            },
                        );
                    }
                }
            }
        }

        // 10. size-budget (warning)
        if let Some(budget) = doc.size_budget() {
            if doc.tokens > budget {
                push_finding(
                    &mut findings,
                    &ignored,
                    Finding {
                        rule: RULE_SIZE_BUDGET.into(),
                        severity: Severity::Warning,
                        file: doc.path.clone(),
                        line: None,
                        target: None,
                        local: None,
                        message: format!(
                            "body is ~{} tokens, exceeding {} budget of {}",
                            doc.tokens,
                            doc.scope.as_deref().unwrap_or("?"),
                            budget
                        ),
                    },
                );
            }
        }
    }

    // 11. Dangling `spec: path#id` comments in scanned test/code files
    if let Some(ref cov) = coverage {
        if !opts.no_coverage {
            for cref in &cov.comment_refs {
                let target = Target {
                    path: cref.spec_path.clone(),
                    section: Some(cref.id.clone()),
                };
                if project.resolve_target_text(&target).is_none() {
                    push_finding(
                        &mut findings,
                        &ignored,
                        Finding {
                            rule: RULE_DANGLING_REF.into(),
                            severity: Severity::Error,
                            file: cref.file.clone(),
                            line: Some(cref.line),
                            target: Some(target.display()),
                            local: None,
                            message: format!(
                                "dangling `spec:` link `{}` (missing file, anchor, or assertion)",
                                target.display()
                            ),
                        },
                    );
                }
            }
        }
    }

    // Filter findings to requested files if any were passed on the CLI.
    if !filter_set.is_empty() {
        findings.retain(|f| filter_set.contains(&f.file));
    }

    Ok(findings)
}

fn check_duplicate_ids(doc: &SpecDoc, ignored: &HashSet<String>, findings: &mut Vec<Finding>) {
    for (id, body_lines) in hash::duplicate_ids(&doc.body) {
        let dup_line = doc.body_start_line + body_lines[1];
        push_finding(
            findings,
            ignored,
            Finding {
                rule: RULE_ANCHOR_NAMESPACE.into(),
                severity: Severity::Error,
                file: doc.path.clone(),
                line: Some(dup_line),
                target: Some(format!("{}#{id}", doc.path)),
                local: None,
                message: format!(
                    "duplicate anchor or assertion ID `{id}` (also on line {})",
                    doc.body_start_line + body_lines[0]
                ),
            },
        );
    }
}

fn deviation_ref_covered(project: &mut Project, doc: &SpecDoc, ref_target: &Target) -> bool {
    for dep in &doc.depends {
        if dep.path != ref_target.path {
            continue;
        }
        // Whole-file dependency covers every Ref in that file.
        let Some(ref dep_sec) = dep.section else {
            return true;
        };
        match &ref_target.section {
            None => {}
            Some(ref_id) => {
                if dep_sec == ref_id {
                    return true;
                }
                if let Some(tdoc) = project.get_or_load_doc(&ref_target.path) {
                    if hash::id_within_section(&tdoc.body, ref_id, dep_sec) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Check whether `scope` agrees with the filename stem (`L0-foo`, `PLAN-L1-bar`, `EPH-PLAN-L2-baz`).
/// `root` files (like `docs/index.md` or `README.md`) and test sentinels (`SPEC.md`) are exempt.
fn scope_matches_filename(scope: &str, stem: &str, spec_path: &str, root_path: &str) -> bool {
    if scope == "root" || spec_path == root_path {
        return true;
    }
    if stem == "SPEC" {
        return true;
    }
    if !matches!(scope, "L0" | "L1" | "L2" | "L3") {
        return false;
    }
    // Segments separated by `-` before the lowercase name portion: e.g. `EPH-PLAN-L1-auth`.
    // Accept `<scope>-...` or `...-<scope>-...` where preceding segments are uppercase prefixes.
    let parts: Vec<&str> = stem.split('-').collect();
    for (idx, part) in parts.iter().enumerate() {
        if matches!(*part, "L0" | "L1" | "L2" | "L3") {
            return *part == scope && idx + 1 < parts.len();
        }
        // Only uppercase type/lifecycle prefixes may appear before scope.
        if !part
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return false;
        }
    }
    false
}

fn is_ignored(rule: &str, ignored: &HashSet<String>) -> bool {
    if ignored.contains(rule) {
        return true;
    }
    if let Some((_, bare_id)) = rule.split_once('#') {
        if ignored.contains(bare_id) {
            return true;
        }
    }
    false
}

fn push_finding(findings: &mut Vec<Finding>, ignored: &HashSet<String>, finding: Finding) {
    if !is_ignored(&finding.rule, ignored) {
        findings.push(finding);
    }
}

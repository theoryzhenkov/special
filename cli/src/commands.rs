use crate::check::{self, CheckOptions, Finding, Severity};
use crate::config::normalize_spec_path;
use crate::coverage::{CoverageIndex, TestLink};
use crate::error::CliError;
use crate::hash;
use crate::model::Target;
use crate::project::Project;
use crate::review::{self, ReviewChange};
use crate::vcs::{self, CodeDrift, DiffOutcome};
use serde::Serialize;
use std::collections::{HashSet, VecDeque};

pub const JSON_SCHEMA: u32 = 1;

pub struct CommandOutput {
    pub stdout: String,
    pub exit_code: i32,
}

fn ok_out(stdout: String) -> CommandOutput {
    CommandOutput {
        stdout,
        exit_code: 0,
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<String, CliError> {
    serde_json::to_string_pretty(value)
        .map(|mut s| {
            s.push('\n');
            s
        })
        .map_err(|e| CliError::Io(format!("JSON serialization failed: {e}")))
}

// ---------------------------------------------------------------------------
// ls
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct LsItem {
    path: String,
    scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    r#type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    tokens: usize,
    summary: Option<String>,
}

#[derive(Serialize)]
struct LsJson {
    schema: u32,
    command: &'static str,
    files: Vec<LsItem>,
}

pub fn cmd_ls(
    project: &Project,
    dirs: &[String],
    scope: Option<&str>,
    doc_type: Option<&str>,
    code_paths: &[String],
    json: bool,
) -> Result<CommandOutput, CliError> {
    let norm_dirs: Vec<String> = dirs
        .iter()
        .map(|d| {
            let mut s = d.trim().replace('\\', "/");
            while let Some(st) = s.strip_prefix("./") {
                s = st.to_string();
            }
            while s.ends_with('/') {
                s.pop();
            }
            s
        })
        .filter(|d| !d.is_empty() && d != ".")
        .collect();

    let mut items = Vec::new();
    for doc in project.docs.values() {
        if !norm_dirs.is_empty()
            && !norm_dirs
                .iter()
                .any(|d| doc.path == *d || doc.path.starts_with(&format!("{d}/")))
        {
            continue;
        }
        if let Some(sc) = scope {
            if !doc
                .scope
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(sc))
            {
                continue;
            }
        }
        if let Some(tp) = doc_type {
            if !doc
                .doc_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case(tp))
            {
                continue;
            }
        }
        if !code_paths.is_empty() && !project.doc_matches_code(doc, code_paths)? {
            continue;
        }

        items.push(LsItem {
            path: doc.path.clone(),
            scope: doc.scope.clone(),
            r#type: doc.doc_type.clone(),
            status: doc.status.clone(),
            tokens: doc.tokens,
            summary: doc.summary.clone(),
        });
    }

    if json {
        return Ok(ok_out(to_json(&LsJson {
            schema: JSON_SCHEMA,
            command: "ls",
            files: items,
        })?));
    }

    let mut out = String::new();
    for item in items {
        let mut tag = item.scope.unwrap_or_else(|| "?".into());
        if let Some(ref t) = item.r#type {
            tag.push('/');
            tag.push_str(t);
        }
        if let Some(ref st) = item.status {
            tag.push('(');
            tag.push_str(st);
            tag.push(')');
        }
        let sum = item.summary.unwrap_or_default();
        out.push_str(&format!(
            "{}\t{}\t{}t\t{}\n",
            item.path, tag, item.tokens, sum
        ));
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// read
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ReadItem {
    target: String,
    tokens: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
}

#[derive(Serialize)]
struct ReadJson {
    schema: u32,
    command: &'static str,
    mode: &'static str,
    total_tokens: usize,
    items: Vec<ReadItem>,
}

#[derive(Serialize)]
struct MetaItem {
    path: String,
    frontmatter: serde_json::Value,
}

#[derive(Serialize)]
struct MetaJson {
    schema: u32,
    command: &'static str,
    mode: &'static str,
    items: Vec<MetaItem>,
}

pub fn cmd_read(
    project: &mut Project,
    raw_targets: &[String],
    depth: usize,
    paths_only: bool,
    meta_only: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    if raw_targets.is_empty() {
        return Err(CliError::Usage("read requires at least one target".into()));
    }

    let targets: Vec<Target> = raw_targets
        .iter()
        .map(|raw| {
            Target::parse(raw).ok_or_else(|| CliError::Usage(format!("invalid target `{raw}`")))
        })
        .collect::<Result<_, _>>()?;

    if meta_only {
        let mut meta_items = Vec::new();
        let mut text_out = String::new();
        for t in &targets {
            let doc = project
                .get_or_load_doc(&t.path)
                .ok_or_else(|| CliError::MissingTarget(format!("target not found: {}", t.path)))?
                .clone();
            if json {
                let yaml_val: serde_yaml::Value = if doc.has_frontmatter {
                    serde_yaml::from_str(&doc.frontmatter_raw).unwrap_or(serde_yaml::Value::Null)
                } else {
                    serde_yaml::Value::Null
                };
                let json_val = serde_json::to_value(yaml_val).unwrap_or(serde_json::Value::Null);
                meta_items.push(MetaItem {
                    path: doc.path,
                    frontmatter: json_val,
                });
            } else {
                if targets.len() > 1 {
                    text_out.push_str(&format!("=== {} ===\n", doc.path));
                }
                if !doc.frontmatter_raw.is_empty() {
                    text_out.push_str(&doc.frontmatter_raw);
                    if !doc.frontmatter_raw.ends_with('\n') {
                        text_out.push('\n');
                    }
                }
            }
        }
        if json {
            return Ok(ok_out(to_json(&MetaJson {
                schema: JSON_SCHEMA,
                command: "read",
                mode: "meta",
                items: meta_items,
            })?));
        }
        return Ok(ok_out(text_out));
    }

    // BFS up to `depth` hops across `depends` and `context`, deduplicating and breaking cycles.
    let mut visited: HashSet<Target> = HashSet::new();
    let mut loaded_whole_files: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(Target, usize)> = VecDeque::new();
    let mut resolved: Vec<(Target, String, usize)> = Vec::new();

    for t in targets {
        if visited.insert(t.clone()) {
            queue.push_back((t, 0));
        }
    }

    while let Some((target, hop)) = queue.pop_front() {
        // Skip section if its whole file is already bundled.
        if target.section.is_some() && loaded_whole_files.contains(&target.path) {
            continue;
        }
        let text = project.resolve_target_text(&target).ok_or_else(|| {
            CliError::MissingTarget(format!("target not found: {}", target.display()))
        })?;
        let tokens = hash::token_size(&text);
        if target.section.is_none() {
            loaded_whole_files.insert(target.path.clone());
        }
        resolved.push((target.clone(), text, tokens));

        if hop < depth {
            if let Some(doc) = project.get_or_load_doc(&target.path).cloned() {
                for dep in &doc.depends {
                    let next = dep.target();
                    if visited.insert(next.clone()) {
                        queue.push_back((next, hop + 1));
                    }
                }
                for (raw_ctx, _) in &doc.context {
                    if let Some(next) = Target::parse(raw_ctx) {
                        if visited.insert(next.clone()) {
                            queue.push_back((next, hop + 1));
                        }
                    }
                }
            }
        }
    }

    let total_tokens: usize = resolved.iter().map(|(_, _, t)| *t).sum();

    if json {
        let mode = if paths_only { "paths" } else { "content" };
        let items = resolved
            .into_iter()
            .map(|(t, content, tokens)| ReadItem {
                target: t.display(),
                tokens,
                content: if paths_only { None } else { Some(content) },
            })
            .collect();
        return Ok(ok_out(to_json(&ReadJson {
            schema: JSON_SCHEMA,
            command: "read",
            mode,
            total_tokens,
            items,
        })?));
    }

    let mut out = String::new();
    if paths_only {
        for (t, _, tokens) in &resolved {
            out.push_str(&format!("{}\t{}t\n", t.display(), tokens));
        }
        out.push_str(&format!("total\t{total_tokens}t\n"));
        return Ok(ok_out(out));
    }

    let multi = resolved.len() > 1;
    for (idx, (t, content, tokens)) in resolved.into_iter().enumerate() {
        if multi {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!("=== {} ({}t) ===\n", t.display(), tokens));
        }
        out.push_str(&content);
        if !content.ends_with('\n') {
            out.push('\n');
        }
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// check
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct CheckJson {
    schema: u32,
    command: &'static str,
    findings: Vec<Finding>,
}

pub fn cmd_check(
    project: &mut Project,
    opts: &CheckOptions,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let findings = check::run_checks(project, opts)?;
    let has_error = findings.iter().any(|f| f.severity == Severity::Error);
    let has_warning = findings.iter().any(|f| f.severity == Severity::Warning);
    let exit_code = if has_error || (opts.strict && has_warning) {
        1
    } else {
        0
    };

    if json {
        return Ok(CommandOutput {
            stdout: to_json(&CheckJson {
                schema: JSON_SCHEMA,
                command: "check",
                findings,
            })?,
            exit_code,
        });
    }

    let mut out = String::new();
    for f in &findings {
        let sev = match f.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let loc = match f.line {
            Some(l) => format!("{}:{l}", f.file),
            None => f.file.clone(),
        };
        let local_note = match &f.local {
            Some(l) => format!(" [local:#{l}]"),
            None => String::new(),
        };
        out.push_str(&format!(
            "{sev}\t{loc}\t{}\t{}{local_note}\n",
            f.rule, f.message
        ));
    }
    Ok(CommandOutput {
        stdout: out,
        exit_code,
    })
}

// ---------------------------------------------------------------------------
// stale
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct StaleEntry {
    file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    local: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seen: Option<String>,
    current: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff_rev: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diff_unavailable: Option<String>,
}

#[derive(Serialize)]
struct StaleJson {
    schema: u32,
    command: &'static str,
    stale: Vec<StaleEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_drift: Option<Vec<CodeDrift>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_drift_unavailable: Option<String>,
}

pub fn cmd_stale(
    project: &mut Project,
    paths: &[String],
    with_diff: bool,
    with_code: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let selected: Vec<String> = if paths.is_empty() {
        project.docs.keys().cloned().collect()
    } else {
        let mut out = Vec::new();
        for p in paths {
            let norm = normalize_spec_path(p);
            if !project.docs.contains_key(&norm) {
                return Err(CliError::MissingTarget(format!("file not found: {norm}")));
            }
            out.push(norm);
        }
        out
    };

    let mut stale_list = Vec::new();
    let mut code_drift_list = Vec::new();
    let mut code_drift_unavail: Option<String> = None;

    for path in selected {
        let doc = project.docs.get(&path).unwrap().clone();
        for dep in &doc.depends {
            let target = dep.target();
            let Some(current_text) = project.resolve_target_text(&target) else {
                continue;
            };
            let current_hash = hash::content_hash(&current_text);
            if dep.seen.as_deref() == Some(current_hash.as_str()) {
                continue;
            }
            let (diff_rev, diff, diff_unavailable) = if with_diff {
                match vcs::diff_since_seen(
                    &project.config.project_root,
                    &target,
                    dep.seen.as_deref(),
                    &current_text,
                ) {
                    DiffOutcome::Diff { rev, unified } => (Some(rev), Some(unified), None),
                    DiffOutcome::Unavailable(reason) => (None, None, Some(reason)),
                }
            } else {
                (None, None, None)
            };

            stale_list.push(StaleEntry {
                file: doc.path.clone(),
                line: dep.line,
                target: target.display(),
                local: dep.local.clone(),
                seen: dep.seen.clone(),
                current: current_hash,
                diff_rev,
                diff,
                diff_unavailable,
            });
        }

        if with_code && !doc.code.is_empty() {
            match vcs::code_drift_for_spec(&project.config.project_root, &doc.path, &doc.code) {
                Ok(entries) => code_drift_list.extend(entries),
                Err(reason) => {
                    if code_drift_unavail.is_none() {
                        code_drift_unavail = Some(reason);
                    }
                }
            }
        }
    }

    if json {
        return Ok(ok_out(to_json(&StaleJson {
            schema: JSON_SCHEMA,
            command: "stale",
            stale: stale_list,
            code_drift: if with_code {
                Some(code_drift_list)
            } else {
                None
            },
            code_drift_unavailable: code_drift_unavail,
        })?));
    }

    let mut out = String::new();
    for item in &stale_list {
        let seen_s = item.seen.as_deref().unwrap_or("missing");
        let local_s = match &item.local {
            Some(l) => format!("\tlocal:#{l}"),
            None => String::new(),
        };
        out.push_str(&format!(
            "{}\t{}\t{}->{}{local_s}\n",
            item.file, item.target, seen_s, item.current
        ));
        if let Some(ref d) = item.diff {
            out.push_str(d);
            if !d.ends_with('\n') {
                out.push('\n');
            }
        } else if let Some(ref reason) = item.diff_unavailable {
            out.push_str(&format!("  (diff unavailable: {reason})\n"));
        }
    }
    for d in &code_drift_list {
        out.push_str(&format!(
            "code-drift\t{}\t{}\t{}\n",
            d.file, d.code_file, d.reason
        ));
    }
    if let Some(ref reason) = code_drift_unavail {
        out.push_str(&format!("code-drift\tunavailable\t{reason}\n"));
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// deviations
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct DeviationItem {
    register: String,
    line: usize,
    #[serde(rename = "ref")]
    reference: String,
    spec_says: String,
    reality: String,
    rationale: String,
    disposition: String,
}

#[derive(Serialize)]
struct DeviationsJson {
    schema: u32,
    command: &'static str,
    deviations: Vec<DeviationItem>,
}

pub fn cmd_deviations(
    project: &Project,
    raw_targets: &[String],
    include_all: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let filters: Vec<Target> = raw_targets
        .iter()
        .map(|raw| {
            Target::parse(raw).ok_or_else(|| CliError::Usage(format!("invalid target `{raw}`")))
        })
        .collect::<Result<_, _>>()?;

    let mut items = Vec::new();
    for doc in project.docs.values() {
        if !doc
            .doc_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("DEVIATION"))
        {
            continue;
        }
        for row in &doc.deviations {
            let disp = row
                .disposition
                .clone()
                .unwrap_or_else(|| "accepted".to_string());
            if !include_all && disp != "accepted" {
                continue;
            }
            if !filters.is_empty() {
                let Some(ref_t) = Target::parse(&row.reference) else {
                    continue;
                };
                let matches = filters.iter().any(|f| {
                    if f.path != ref_t.path {
                        return false;
                    }
                    match &f.section {
                        None => true,
                        Some(sec) => ref_t.section.as_deref() == Some(sec.as_str()),
                    }
                });
                if !matches {
                    continue;
                }
            }
            items.push(DeviationItem {
                register: doc.path.clone(),
                line: row.line,
                reference: row.reference.clone(),
                spec_says: row.spec_says.clone(),
                reality: row.reality.clone(),
                rationale: row.rationale.clone(),
                disposition: disp,
            });
        }
    }

    if json {
        return Ok(ok_out(to_json(&DeviationsJson {
            schema: JSON_SCHEMA,
            command: "deviations",
            deviations: items,
        })?));
    }

    let mut out = String::new();
    for item in &items {
        out.push_str(&format!(
            "{}\t{}\t{}\t{} (vs {}) — {}\n",
            item.register,
            item.reference,
            item.disposition,
            item.reality,
            item.spec_says,
            item.rationale
        ));
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// review
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ReviewJson {
    schema: u32,
    command: &'static str,
    updated: Vec<ReviewChange>,
}

pub fn cmd_review(
    project: &mut Project,
    files: &[String],
    only: &[String],
    all: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    if !all && files.is_empty() {
        return Err(CliError::Usage(
            "review requires explicit file paths or --all".into(),
        ));
    }
    if all && !files.is_empty() {
        return Err(CliError::Usage(
            "review accepts either file paths or --all, not both".into(),
        ));
    }

    let target_files: Vec<String> = if all {
        project.docs.keys().cloned().collect()
    } else {
        files.to_vec()
    };

    let only_targets: Vec<Target> = only
        .iter()
        .map(|raw| {
            Target::parse(raw)
                .ok_or_else(|| CliError::Usage(format!("invalid --only target `{raw}`")))
        })
        .collect::<Result<_, _>>()?;

    let changes = review::run_review(project, &target_files, &only_targets)?;

    if json {
        return Ok(ok_out(to_json(&ReviewJson {
            schema: JSON_SCHEMA,
            command: "review",
            updated: changes,
        })?));
    }

    let mut out = String::new();
    for ch in &changes {
        let old = ch.old_seen.as_deref().unwrap_or("missing");
        out.push_str(&format!(
            "{}\t{}\t{}->{}\n",
            ch.file, ch.target, old, ch.new_seen
        ));
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// dependents
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct DependentsJson {
    schema: u32,
    command: &'static str,
    target: String,
    dependents: Vec<String>,
}

pub fn cmd_dependents(
    project: &mut Project,
    raw_target: &str,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let target = Target::parse(raw_target)
        .ok_or_else(|| CliError::Usage(format!("invalid target `{raw_target}`")))?;

    if project.resolve_target_text(&target).is_none() {
        return Err(CliError::MissingTarget(format!(
            "target not found: {}",
            target.display()
        )));
    }

    let deps = project.dependents_of(&target);

    if json {
        return Ok(ok_out(to_json(&DependentsJson {
            schema: JSON_SCHEMA,
            command: "dependents",
            target: target.display(),
            dependents: deps,
        })?));
    }

    let mut out = String::new();
    for d in deps {
        out.push_str(&d);
        out.push('\n');
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// assertions
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct AssertionItem {
    file: String,
    id: String,
    severity: String,
    line: usize,
    text: String,
    covered: bool,
    tests: Vec<TestLink>,
}

#[derive(Serialize)]
struct AssertionsJson {
    schema: u32,
    command: &'static str,
    assertions: Vec<AssertionItem>,
}

pub fn cmd_assertions(
    project: &Project,
    paths: &[String],
    uncovered_only: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let selected: Vec<String> = if paths.is_empty() {
        project.docs.keys().cloned().collect()
    } else {
        let mut out = Vec::new();
        for p in paths {
            let norm = normalize_spec_path(p);
            if !project.docs.contains_key(&norm) {
                return Err(CliError::MissingTarget(format!("file not found: {norm}")));
            }
            out.push(norm);
        }
        out
    };

    let cov = CoverageIndex::scan(project)?;
    let mut items = Vec::new();
    for path in selected {
        let doc = project.docs.get(&path).unwrap();
        for a in &doc.assertions {
            let tests = cov.links_for(&doc.path, &a.id).to_vec();
            let covered = !tests.is_empty();
            if uncovered_only && covered {
                continue;
            }
            items.push(AssertionItem {
                file: doc.path.clone(),
                id: a.id.clone(),
                severity: a.severity.clone(),
                line: a.line,
                text: a.text.clone(),
                covered,
                tests,
            });
        }
    }

    if json {
        return Ok(ok_out(to_json(&AssertionsJson {
            schema: JSON_SCHEMA,
            command: "assertions",
            assertions: items,
        })?));
    }

    let mut out = String::new();
    for a in &items {
        let cov_tag = if a.covered {
            format!("covered({})", a.tests.len())
        } else {
            "uncovered".to_string()
        };
        out.push_str(&format!(
            "{}#{}\t{}\t{}\t{}\n",
            a.file, a.id, a.severity, cov_tag, a.text
        ));
    }
    Ok(ok_out(out))
}

// ---------------------------------------------------------------------------
// hash
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct HashJson {
    schema: u32,
    command: &'static str,
    target: String,
    hash: String,
}

pub fn cmd_hash(
    project: &mut Project,
    raw_target: &str,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let target = Target::parse(raw_target)
        .ok_or_else(|| CliError::Usage(format!("invalid target `{raw_target}`")))?;

    let h = project.target_hash(&target).ok_or_else(|| {
        CliError::MissingTarget(format!(
            "target not found or ambiguous: {}",
            target.display()
        ))
    })?;

    if json {
        return Ok(ok_out(to_json(&HashJson {
            schema: JSON_SCHEMA,
            command: "hash",
            target: target.display(),
            hash: h,
        })?));
    }

    Ok(ok_out(format!("{h}\n")))
}

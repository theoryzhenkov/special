use crate::check::{self, CheckOptions, Severity, link_matches_target, matches_any_path};
use crate::config::normalize_path;
use crate::error::CliError;
use crate::graph::{Graph, build_globset};
use crate::model::{NodeKind, SectionInfo, Target};
use crate::review;
use serde::Serialize;
use serde_json::{Map, Value as JsonValue};
use std::collections::{HashSet, VecDeque};

// @special: docs/L1-cli#json@28d6fdb933eb
pub const JSON_SCHEMA: u32 = 2;

#[derive(Debug)]
pub struct CommandOutput {
    pub stdout: String,
    pub exit_code: i32,
}

#[derive(Debug, Default)]
pub struct LsOptions {
    pub paths: Vec<String>,
    pub for_files: Vec<String>,
    pub inbound: Option<String>,
    pub outbound: Option<String>,
    pub stale: bool,
    pub fields: Vec<String>,
    pub ephemeral: bool,
    pub all: bool,
    pub sections: bool,
    pub code: bool,
    pub json: bool,
}

#[derive(Debug, Default)]
pub struct ReadOptions {
    pub targets: Vec<String>,
    pub depth: usize,
    pub max_tokens: Option<usize>,
    pub paths_only: bool,
    pub meta_only: bool,
    pub json: bool,
}

#[derive(Debug, Serialize)]
struct LinkJson {
    kind: String,
    target: String,
    local: Option<String>,
    seen: Option<String>,
    stale: bool,
    line: usize,
}

#[derive(Debug, Serialize)]
struct NodeJson {
    path: String,
    kind: NodeKind,
    ephemeral: bool,
    tokens: usize,
    hash: String,
    summary: Option<String>,
    meta: Map<String, JsonValue>,
    code_globs: Vec<String>,
    sections: Vec<SectionInfo>,
    links: Vec<LinkJson>,
}

// @special: docs/L1-cli#cmd-ls@6263f691074d
pub fn cmd_ls(graph: &mut Graph, opts: &LsOptions) -> Result<CommandOutput, CliError> {
    let path_filters: Vec<String> = opts.paths.iter().map(|p| normalize_path(p)).collect();
    let explicit_ephemeral_path = path_filters
        .iter()
        .any(|p| graph.is_ephemeral_path(p) || graph.is_ephemeral_path(&format!("{p}/x")));

    let for_norm: Vec<String> = opts.for_files.iter().map(|f| normalize_path(f)).collect();

    let inbound_target = match &opts.inbound {
        Some(raw) => Some(Target::parse(raw)?),
        None => None,
    };

    let outbound_set: Option<HashSet<String>> = match &opts.outbound {
        Some(raw) => {
            let src = Target::parse(raw)?;
            let node = graph
                .get_or_load_node(&src.path)
                .ok_or_else(|| {
                    CliError::MissingTarget(format!("target not found: {}", src.display()))
                })?
                .clone();
            let mut set = HashSet::new();
            for link in &node.links {
                if src.section.is_none() || link.local == src.section {
                    set.insert(link.target.path.clone());
                }
            }
            Some(set)
        }
        None => None,
    };

    let mut field_filters: Vec<(String, String)> = Vec::new();
    for raw in &opts.fields {
        let Some((k, v)) = raw.split_once('=') else {
            return Err(CliError::Usage(format!(
                "invalid --field `{raw}` (expected key=value)"
            )));
        };
        field_filters.push((k.trim().to_string(), v.trim().to_string()));
    }

    graph.load_link_targets();
    let graph = &*graph;
    let linked_from_file: HashSet<&str> = for_norm
        .iter()
        .filter_map(|f| graph.nodes.get(f))
        .flat_map(|src| &src.links)
        .map(|l| l.target.path.as_str())
        .collect();
    let mut matched: Vec<NodeJson> = Vec::new();

    for node in graph.nodes.values() {
        // Node kind filter: default is doc only unless --code, --for, --inbound, or --outbound is set.
        if node.kind == NodeKind::Code
            && !opts.code
            && opts.for_files.is_empty()
            && opts.inbound.is_none()
            && opts.outbound.is_none()
        {
            continue;
        }

        // Ephemeral visibility filter.
        if opts.ephemeral {
            if !node.ephemeral {
                continue;
            }
        } else if !opts.all && !explicit_ephemeral_path && node.ephemeral {
            continue;
        }

        if !path_filters.is_empty() && !matches_any_path(&node.path, &path_filters) {
            continue;
        }

        if !for_norm.is_empty() {
            let glob_match = if node.code_globs.is_empty() {
                false
            } else {
                let gs = build_globset(&node.code_globs)?;
                for_norm.iter().any(|f| gs.is_match(f))
            };
            let outbound_to_file = node.links.iter().any(|l| for_norm.contains(&l.target.path));
            let inbound_from_file = linked_from_file.contains(node.path.as_str());
            if !glob_match && !outbound_to_file && !inbound_from_file {
                continue;
            }
        }

        if let Some(ref target) = inbound_target
            && !node
                .links
                .iter()
                .any(|l| link_matches_target(&l.target, target))
        {
            continue;
        }

        if let Some(ref out_set) = outbound_set
            && !out_set.contains(&node.path)
        {
            continue;
        }

        if !field_filters.is_empty() {
            let ok = field_filters.iter().all(|(k, v)| {
                node.meta.get(k).is_some_and(|mv| match mv {
                    JsonValue::String(s) => s == v,
                    JsonValue::Number(n) => n.to_string() == *v,
                    JsonValue::Bool(b) => b.to_string() == *v,
                    _ => false,
                })
            });
            if !ok {
                continue;
            }
        }

        let mut links_json = Vec::with_capacity(node.links.len());
        let mut any_stale = false;
        for link in &node.links {
            let stale = graph.is_link_stale(link).unwrap_or(false);
            if stale {
                any_stale = true;
            }
            links_json.push(LinkJson {
                kind: link.kind.clone(),
                target: link.target.display(),
                local: link.local.clone(),
                seen: link.seen.clone(),
                stale,
                line: link.line,
            });
        }

        if opts.stale && !any_stale {
            continue;
        }

        matched.push(NodeJson {
            path: node.path.clone(),
            kind: node.kind,
            ephemeral: node.ephemeral,
            tokens: node.tokens,
            hash: node.hash.clone(),
            summary: node.summary.clone(),
            meta: node.meta.clone(),
            code_globs: node.code_globs.clone(),
            sections: node.sections.clone(),
            links: links_json,
        });
    }

    if opts.json {
        #[derive(Serialize)]
        struct Resp<'a> {
            schema: u32,
            command: &'static str,
            root: &'a Option<String>,
            nodes: &'a [NodeJson],
        }
        let body = serde_json::to_string_pretty(&Resp {
            schema: JSON_SCHEMA,
            command: "ls",
            root: &graph.config.root,
            nodes: &matched,
        })
        .map_err(|e| CliError::Io(e.to_string()))?;
        return Ok(CommandOutput {
            stdout: format!("{body}\n"),
            exit_code: 0,
        });
    }

    let mut out = String::new();
    for n in &matched {
        let mut cols = vec![n.path.clone(), format!("{}t", n.tokens)];
        if let Some(JsonValue::String(scope)) = n.meta.get("scope") {
            cols.push(scope.clone());
        } else if n.kind == NodeKind::Code {
            cols.push("code".to_string());
        }
        if n.ephemeral {
            cols.push("eph".to_string());
        }
        if let Some(sum) = &n.summary {
            cols.push(sum.clone());
        }
        out.push_str(&cols.join("\t"));
        out.push('\n');

        if opts.sections {
            for sec in &n.sections {
                out.push_str(&format!(
                    "  #{}\t{}t\t{}\t{}\n",
                    sec.id, sec.tokens, sec.hash, sec.kind
                ));
            }
        }
    }

    Ok(CommandOutput {
        stdout: out,
        exit_code: 0,
    })
}

#[derive(Debug, Serialize)]
struct ReadItemJson {
    target: String,
    depth: usize,
    tokens: usize,
    hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<Map<String, JsonValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    links: Option<Vec<LinkJson>>,
}

#[derive(Debug, Serialize)]
struct TruncatedItemJson {
    target: String,
    depth: usize,
    tokens: usize,
}

// @special: docs/L1-cli#cmd-read@106f6d8f129c
pub fn cmd_read(graph: &mut Graph, opts: &ReadOptions) -> Result<CommandOutput, CliError> {
    if opts.targets.is_empty() {
        return Err(CliError::Usage("read requires at least one target".into()));
    }

    let initial: Vec<Target> = opts
        .targets
        .iter()
        .map(|raw| Target::parse(raw))
        .collect::<Result<_, _>>()?;

    let mut queue: VecDeque<(Target, usize)> = VecDeque::new();
    let mut visited: HashSet<Target> = HashSet::new();
    for t in initial {
        if visited.insert(t.clone()) {
            queue.push_back((t, 0));
        }
    }

    let mut items: Vec<ReadItemJson> = Vec::new();
    let mut truncated: Vec<TruncatedItemJson> = Vec::new();
    let mut total_tokens = 0usize;

    while let Some((target, d)) = queue.pop_front() {
        // Load whatever this step looks at, so the rest can borrow from the graph.
        if let Some(node) = graph.get_or_load_node(&target.path)
            && (d < opts.depth || opts.meta_only)
        {
            let linked: Vec<String> = node.links.iter().map(|l| l.target.path.clone()).collect();
            for path in &linked {
                graph.get_or_load_node(path);
            }
        }
        let graph = &*graph;
        let resolved = graph.resolve(&target).ok_or_else(|| {
            CliError::MissingTarget(format!("target not found: {}", target.display()))
        })?;

        // Respect `--max-tokens` for expanded hops (`d > 0`); depth-0 targets are always included.
        if d > 0
            && let Some(limit) = opts.max_tokens
            && total_tokens + resolved.tokens > limit
        {
            truncated.push(TruncatedItemJson {
                target: target.display(),
                depth: d,
                tokens: resolved.tokens,
            });
            continue;
        }

        total_tokens += resolved.tokens;

        let node_opt = graph.node(&target.path);

        // Queue outgoing `bundle = true` links if `d < opts.depth`.
        if d < opts.depth
            && let Some(node) = node_opt
        {
            for link in &node.links {
                if !link.bundle {
                    continue;
                }
                // When reading a specific section, follow file-level links and links attached to that section.
                if let Some(ref cur_sec) = target.section
                    && let Some(ref local) = link.local
                    && local != cur_sec
                {
                    continue;
                }
                if !visited.contains(&link.target)
                    && graph.resolve(&link.target).is_some()
                    && visited.insert(link.target.clone())
                {
                    queue.push_back((link.target.clone(), d + 1));
                }
            }
        }

        let (text, meta, links) = if opts.paths_only {
            (None, None, None)
        } else if opts.meta_only {
            let meta_map = node_opt.map(|n| n.meta.clone()).unwrap_or_default();
            let mut link_list = Vec::new();
            if let Some(node) = node_opt {
                for l in &node.links {
                    let stale = graph.is_link_stale(l).unwrap_or(false);
                    link_list.push(LinkJson {
                        kind: l.kind.clone(),
                        target: l.target.display(),
                        local: l.local.clone(),
                        seen: l.seen.clone(),
                        stale,
                        line: l.line,
                    });
                }
            }
            (None, Some(meta_map), Some(link_list))
        } else {
            (Some(resolved.text.to_string()), None, None)
        };

        items.push(ReadItemJson {
            target: target.display(),
            depth: d,
            tokens: resolved.tokens,
            hash: resolved.hash.to_string(),
            text,
            meta,
            links,
        });
    }

    if opts.json {
        #[derive(Serialize)]
        struct Resp<'a> {
            schema: u32,
            command: &'static str,
            total_tokens: usize,
            items: &'a [ReadItemJson],
            truncated: &'a [TruncatedItemJson],
        }
        let body = serde_json::to_string_pretty(&Resp {
            schema: JSON_SCHEMA,
            command: "read",
            total_tokens,
            items: &items,
            truncated: &truncated,
        })
        .map_err(|e| CliError::Io(e.to_string()))?;
        return Ok(CommandOutput {
            stdout: format!("{body}\n"),
            exit_code: 0,
        });
    }

    let mut out = String::new();
    if opts.paths_only {
        for item in &items {
            out.push_str(&format!(
                "{}\t{}t\td={}\t{}\n",
                item.target, item.tokens, item.depth, item.hash
            ));
        }
        out.push_str(&format!("total\t{total_tokens}t\n"));
        for tr in &truncated {
            out.push_str(&format!(
                "truncated\t{}\t{}t\td={}\n",
                tr.target, tr.tokens, tr.depth
            ));
        }
    } else if opts.meta_only {
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!(
                "=== {} ({}t, hash={}) ===\n",
                item.target, item.tokens, item.hash
            ));
            if let Some(meta) = &item.meta
                && !meta.is_empty()
            {
                let json =
                    serde_json::to_string_pretty(meta).map_err(|e| CliError::Io(e.to_string()))?;
                out.push_str(&json);
                out.push('\n');
            }
            if let Some(links) = &item.links {
                for l in links {
                    let seen = l.seen.as_deref().unwrap_or("-");
                    let stale = if l.stale { " [stale]" } else { "" };
                    out.push_str(&format!(
                        "  {} -> {} @{}{}\n",
                        l.kind, l.target, seen, stale
                    ));
                }
            }
        }
    } else {
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            if items.len() > 1 || !truncated.is_empty() {
                out.push_str(&format!("=== {} ({}t) ===\n", item.target, item.tokens));
            }
            if let Some(text) = &item.text {
                out.push_str(text);
                if !text.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
        if !truncated.is_empty() {
            out.push_str("\n--- truncated (exceeded --max-tokens) ---\n");
            for tr in &truncated {
                out.push_str(&format!("{} ({}t, d={})\n", tr.target, tr.tokens, tr.depth));
            }
        }
    }

    Ok(CommandOutput {
        stdout: out,
        exit_code: 0,
    })
}

// @special: docs/L1-cli#cmd-check@a099a3e80cee
pub fn cmd_check(
    graph: &mut Graph,
    opts: &CheckOptions,
    strict: bool,
    json: bool,
) -> Result<CommandOutput, CliError> {
    let findings = check::run_check(graph, opts);
    let has_errors = findings.iter().any(|f| f.severity == Severity::Error);
    let has_warnings = findings.iter().any(|f| f.severity == Severity::Warning);
    let exit_code = if has_errors || (strict && has_warnings) {
        1
    } else {
        0
    };

    if json {
        #[derive(Serialize)]
        struct Resp<'a> {
            schema: u32,
            command: &'static str,
            findings: &'a [check::Finding],
        }
        let body = serde_json::to_string_pretty(&Resp {
            schema: JSON_SCHEMA,
            command: "check",
            findings: &findings,
        })
        .map_err(|e| CliError::Io(e.to_string()))?;
        return Ok(CommandOutput {
            stdout: format!("{body}\n"),
            exit_code,
        });
    }

    let mut out = String::new();
    for f in &findings {
        let loc = match f.line {
            Some(l) => format!("{}:{l}", f.file),
            None => f.file.clone(),
        };
        let target_col = f.target.as_deref().unwrap_or("-");
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            f.severity.as_str(),
            f.rule,
            loc,
            target_col,
            f.message
        ));
        if let Some(diff) = &f.diff {
            for dline in diff.lines() {
                out.push_str("  ");
                out.push_str(dline);
                out.push('\n');
            }
        }
    }

    Ok(CommandOutput {
        stdout: out,
        exit_code,
    })
}

// @special: docs/L1-cli#cmd-review@5696d01df13f
pub fn cmd_review(
    graph: &mut Graph,
    paths: &[String],
    all: bool,
    only: &[String],
    json: bool,
) -> Result<CommandOutput, CliError> {
    if !all && paths.is_empty() {
        return Err(CliError::Usage(
            "review requires explicit file paths or --all".into(),
        ));
    }

    let target_files: Vec<String> = if all {
        graph.nodes.keys().cloned().collect()
    } else {
        paths.to_vec()
    };

    let only_targets: Vec<Target> = only
        .iter()
        .map(|s| Target::parse(s))
        .collect::<Result<_, _>>()?;

    let updated = review::run_review(graph, &target_files, &only_targets)?;

    if json {
        #[derive(Serialize)]
        struct Resp<'a> {
            schema: u32,
            command: &'static str,
            updated: &'a [review::ReviewChange],
        }
        let body = serde_json::to_string_pretty(&Resp {
            schema: JSON_SCHEMA,
            command: "review",
            updated: &updated,
        })
        .map_err(|e| CliError::Io(e.to_string()))?;
        return Ok(CommandOutput {
            stdout: format!("{body}\n"),
            exit_code: 0,
        });
    }

    let mut out = String::new();
    for u in &updated {
        let old = u.old_seen.as_deref().unwrap_or("(none)");
        out.push_str(&format!(
            "{}:{}\t{}\t{} -> {}\n",
            u.file, u.line, u.target, old, u.new_seen
        ));
    }

    Ok(CommandOutput {
        stdout: out,
        exit_code: 0,
    })
}

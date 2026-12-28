pub mod check;
pub mod commands;
pub mod config;
pub mod error;
pub mod graph;
pub mod hash;
pub mod model;
pub mod review;
pub mod vcs;

use crate::check::CheckOptions;
use crate::commands::{CommandOutput, JSON_SCHEMA, LsOptions, ReadOptions};
use crate::error::CliError;
use crate::graph::Graph;
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Parser)]
#[command(
    name = "special",
    version,
    about = "Verified link graph and section-query engine for Markdown and code (SPECial 0.3)"
)]
pub struct Cli {
    /// Emit machine-readable JSON (schema 2)
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// List nodes matching filters
    Ls {
        /// Restrict to files under these paths
        paths: Vec<String>,
        /// Match docs whose `code` globs cover these files, or nodes linked to/from them
        #[arg(long = "for", value_name = "FILE")]
        for_files: Vec<String>,
        /// Match nodes containing a link to this target
        #[arg(long, value_name = "TARGET")]
        inbound: Option<String>,
        /// Match nodes linked from this target
        #[arg(long, value_name = "TARGET")]
        outbound: Option<String>,
        /// Only list nodes with stale links
        #[arg(long)]
        stale: bool,
        /// Filter by frontmatter field (`key=value`, repeatable)
        #[arg(long = "field", value_name = "KEY=VAL")]
        fields: Vec<String>,
        /// Only list ephemeral nodes
        #[arg(long, conflicts_with = "all")]
        ephemeral: bool,
        /// Include ephemeral nodes alongside permanent nodes
        #[arg(long)]
        all: bool,
        /// Show sections/regions with token sizes and hashes
        #[arg(long)]
        sections: bool,
        /// Include code nodes carrying @special markers
        #[arg(long)]
        code: bool,
    },

    /// Read files, Markdown sections, or code regions with bounded link expansion
    Read {
        /// Targets (`path` or `path#id`)
        targets: Vec<String>,
        /// Follow bundle=true links up to N hops
        #[arg(long, default_value_t = 0)]
        depth: usize,
        /// Stop expanding further hops once total tokens would exceed this limit
        #[arg(long = "max-tokens", value_name = "TOKENS")]
        max_tokens: Option<usize>,
        /// List resolved targets and token totals without bodies
        #[arg(long)]
        paths: bool,
        /// Print metadata, links, and hashes instead of bodies
        #[arg(long)]
        meta: bool,
    },

    /// Validate the link graph and active profile
    Check {
        /// Limit findings to these paths
        paths: Vec<String>,
        /// Exit 1 on warnings as well as errors
        #[arg(long)]
        strict: bool,
        /// Attach VCS unified diffs for stale links
        #[arg(long)]
        diff: bool,
        /// Suppress findings with this rule ID (repeatable)
        #[arg(long = "ignore", value_name = "RULE")]
        ignore: Vec<String>,
        /// Skip findings originating from ephemeral files
        #[arg(long = "no-ephemeral")]
        no_ephemeral: bool,
    },

    /// Update stale @seen hashes in frontmatter and inline code comments
    Review {
        /// Files to review
        paths: Vec<String>,
        /// Restrict updates to links targeting these addresses (repeatable)
        #[arg(long = "only", value_name = "TARGET")]
        only: Vec<String>,
        /// Review all scanned files
        #[arg(long)]
        all: bool,
    },
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Command::Ls { .. } => "ls",
            Command::Read { .. } => "read",
            Command::Check { .. } => "check",
            Command::Review { .. } => "review",
        }
    }
}

pub fn run_from_args<I, S>(args: I, cwd: &Path) -> CommandOutput
where
    I: IntoIterator<Item = S>,
    S: Into<std::ffi::OsString> + Clone,
{
    let raw_args: Vec<String> = args
        .into_iter()
        .map(|s| s.into().to_string_lossy().into_owned())
        .collect();
    let wants_json = raw_args.iter().any(|a| a == "--json");

    let cli = match Cli::try_parse_from(&raw_args) {
        Ok(c) => c,
        Err(e) => {
            use clap::error::ErrorKind;
            match e.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    return CommandOutput {
                        stdout: e.to_string(),
                        exit_code: 0,
                    };
                }
                _ => {
                    return format_error(
                        raw_args.get(1).map(|s| s.as_str()).unwrap_or("special"),
                        wants_json,
                        CliError::Usage(e.to_string().trim().to_string()),
                    );
                }
            }
        }
    };

    let cmd_name = cli.command.name();
    match dispatch(&cli, cwd) {
        Ok(out) => out,
        Err(err) => format_error(cmd_name, cli.json, err),
    }
}

fn dispatch(cli: &Cli, cwd: &Path) -> Result<CommandOutput, CliError> {
    let mut graph = Graph::load(cwd)?;
    match &cli.command {
        Command::Ls {
            paths,
            for_files,
            inbound,
            outbound,
            stale,
            fields,
            ephemeral,
            all,
            sections,
            code,
        } => commands::cmd_ls(
            &mut graph,
            &LsOptions {
                paths: paths.clone(),
                for_files: for_files.clone(),
                inbound: inbound.clone(),
                outbound: outbound.clone(),
                stale: *stale,
                fields: fields.clone(),
                ephemeral: *ephemeral,
                all: *all,
                sections: *sections,
                code: *code,
                json: cli.json,
            },
        ),
        Command::Read {
            targets,
            depth,
            max_tokens,
            paths,
            meta,
        } => commands::cmd_read(
            &mut graph,
            &ReadOptions {
                targets: targets.clone(),
                depth: *depth,
                max_tokens: *max_tokens,
                paths_only: *paths,
                meta_only: *meta,
                json: cli.json,
            },
        ),
        Command::Check {
            paths,
            strict,
            diff,
            ignore,
            no_ephemeral,
        } => commands::cmd_check(
            &mut graph,
            &CheckOptions {
                paths: paths.clone(),
                ignore_rules: ignore.clone(),
                no_ephemeral: *no_ephemeral,
                diff: *diff,
            },
            *strict,
            cli.json,
        ),
        Command::Review { paths, only, all } => {
            commands::cmd_review(&mut graph, paths, *all, only, cli.json)
        }
    }
}

fn format_error(cmd_name: &str, json: bool, err: CliError) -> CommandOutput {
    let code = err.exit_code();
    if json {
        #[derive(Serialize)]
        struct ErrResp<'a> {
            schema: u32,
            command: &'a str,
            error: String,
        }
        let body = serde_json::to_string_pretty(&ErrResp {
            schema: JSON_SCHEMA,
            command: cmd_name,
            error: err.to_string(),
        })
        .unwrap_or_else(|_| format!("{{\"schema\":{JSON_SCHEMA},\"error\":\"{err}\"}}"));
        CommandOutput {
            stdout: format!("{body}\n"),
            exit_code: code,
        }
    } else {
        CommandOutput {
            stdout: format!("error: {err}\n"),
            exit_code: code,
        }
    }
}

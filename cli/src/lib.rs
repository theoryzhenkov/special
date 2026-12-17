pub mod check;
pub mod commands;
pub mod config;
pub mod coverage;
pub mod error;
pub mod hash;
pub mod model;
pub mod project;
pub mod review;
pub mod vcs;

use crate::check::CheckOptions;
use crate::commands::{CommandOutput, JSON_SCHEMA};
use crate::config::Config;
use crate::error::CliError;
use crate::project::Project;
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::path::Path;

#[derive(Parser, Debug)]
#[command(name = "special", version, about = "SPECial 0.2 specification CLI")]
pub struct Cli {
    /// Emit machine-readable JSON (schema 1) to stdout.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// List specs with scope, type, status, body token size, and summary.
    Ls {
        /// Optional directories (domains) to filter by.
        dirs: Vec<String>,
        /// Filter by scope (root, L0, L1, L2, L3).
        #[arg(long)]
        scope: Option<String>,
        /// Filter by document type (PLAN, ISSUE, RFC, DEVIATION, etc.).
        #[arg(long = "type")]
        doc_type: Option<String>,
        /// Filter to specs whose `code` globs match any of these project-relative paths.
        #[arg(long = "code", num_args = 1..)]
        code: Vec<String>,
    },
    /// Read files, sections, or assertions; optionally bundle depends and context.
    Read {
        /// Targets as `path` or `path#id`.
        targets: Vec<String>,
        /// Bundle `depends` and `context` targets up to N hops (default 0).
        #[arg(long, short = 'd', default_value_t = 0)]
        depth: usize,
        /// Print resolved targets and token totals without bodies.
        #[arg(long)]
        paths: bool,
        /// Print frontmatter only.
        #[arg(long)]
        meta: bool,
    },
    /// Validate specs, references, staleness, budgets, and assertion coverage.
    Check {
        /// Exit 1 on warnings as well as errors.
        #[arg(long)]
        strict: bool,
        /// Skip assertion-coverage checks and test scanning.
        #[arg(long)]
        no_coverage: bool,
        /// Suppress specific rules (full `path#id` or bare `id`).
        #[arg(long = "ignore")]
        ignore: Vec<String>,
        /// Optional spec files to filter reported findings to.
        paths: Vec<String>,
    },
    /// List stale `depends` entries (with `local` when set), optionally diffing VCS history.
    Stale {
        /// Show unified diff of each stale target since its recorded `seen` hash.
        #[arg(long)]
        diff: bool,
        /// Also report advisory VCS code drift for files matching spec `code` globs.
        #[arg(long)]
        code: bool,
        /// Optional spec files to inspect.
        paths: Vec<String>,
    },
    /// Record reviews by updating `seen` hashes in frontmatter.
    Review {
        /// Update `seen` on every SPECial file in the project.
        #[arg(long)]
        all: bool,
        /// Limit updates to `depends` entries naming these targets.
        #[arg(long = "only")]
        only: Vec<String>,
        /// Spec files to update.
        paths: Vec<String>,
    },
    /// List files whose `depends` name a target (computed strictly from `depends`).
    Dependents {
        /// Target as `path` or `path#id`.
        target: String,
    },
    /// List standing rows from `type: DEVIATION` registers, optionally filtered by target.
    Deviations {
        /// Include superseded and reconciled-into-spec rows as well as accepted ones.
        #[arg(long)]
        all: bool,
        /// Optional spec targets (`path` or `path#id`) to filter `Ref` by.
        targets: Vec<String>,
    },
    /// List assertions, severities, and linked test coverage.
    Assertions {
        /// Show only assertions with no linked test.
        #[arg(long)]
        uncovered: bool,
        /// Optional spec files to inspect.
        paths: Vec<String>,
    },
    /// Print the 12-hex content hash of a file, section, or assertion.
    Hash {
        /// Target as `path` or `path#id`.
        target: String,
    },
}

impl Commands {
    pub fn name(&self) -> &'static str {
        match self {
            Commands::Ls { .. } => "ls",
            Commands::Read { .. } => "read",
            Commands::Check { .. } => "check",
            Commands::Stale { .. } => "stale",
            Commands::Review { .. } => "review",
            Commands::Dependents { .. } => "dependents",
            Commands::Deviations { .. } => "deviations",
            Commands::Assertions { .. } => "assertions",
            Commands::Hash { .. } => "hash",
        }
    }
}

#[derive(Serialize)]
struct ErrorJson<'a> {
    schema: u32,
    command: &'a str,
    error: String,
}

/// Run the CLI from an explicit argv slice and working directory (testable seam).
pub fn run_from<I, T>(args: I, cwd: &Path) -> (String, String, i32)
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let raw_args: Vec<String> = args
        .into_iter()
        .map(|a| a.into().to_string_lossy().into_owned())
        .collect();
    let wants_json = raw_args.iter().any(|a| a == "--json");

    let cli = match Cli::try_parse_from(&raw_args) {
        Ok(c) => c,
        Err(err) => {
            use clap::error::ErrorKind;
            match err.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    return (err.to_string(), String::new(), 0);
                }
                _ => {
                    if wants_json {
                        let cmd = raw_args
                            .iter()
                            .skip(1)
                            .find(|a| !a.starts_with('-'))
                            .map(|s| s.as_str())
                            .unwrap_or("special");
                        let j = serde_json::to_string_pretty(&ErrorJson {
                            schema: JSON_SCHEMA,
                            command: cmd,
                            error: err.to_string().trim().to_string(),
                        })
                        .unwrap_or_default()
                            + "\n";
                        return (j, String::new(), 2);
                    }
                    return (String::new(), err.to_string(), 2);
                }
            }
        }
    };

    let cmd_name = cli.command.name();
    match dispatch(cli, cwd) {
        Ok(CommandOutput { stdout, exit_code }) => (stdout, String::new(), exit_code),
        Err(err) => {
            let code = err.exit_code();
            if wants_json {
                let j = serde_json::to_string_pretty(&ErrorJson {
                    schema: JSON_SCHEMA,
                    command: cmd_name,
                    error: err.to_string(),
                })
                .unwrap_or_default()
                    + "\n";
                (j, String::new(), code)
            } else {
                (String::new(), format!("error: {err}\n"), code)
            }
        }
    }
}

fn dispatch(cli: Cli, cwd: &Path) -> Result<CommandOutput, CliError> {
    let config = Config::discover(cwd)?;
    let mut project = Project::load(config)?;

    match cli.command {
        Commands::Ls {
            dirs,
            scope,
            doc_type,
            code,
        } => commands::cmd_ls(
            &project,
            &dirs,
            scope.as_deref(),
            doc_type.as_deref(),
            &code,
            cli.json,
        ),
        Commands::Read {
            targets,
            depth,
            paths,
            meta,
        } => commands::cmd_read(&mut project, &targets, depth, paths, meta, cli.json),
        Commands::Check {
            strict,
            no_coverage,
            ignore,
            paths,
        } => {
            let opts = CheckOptions {
                strict,
                no_coverage,
                ignore_rules: ignore,
                filter_files: paths,
            };
            commands::cmd_check(&mut project, &opts, cli.json)
        }
        Commands::Stale { diff, code, paths } => {
            commands::cmd_stale(&mut project, &paths, diff, code, cli.json)
        }
        Commands::Review { all, only, paths } => {
            commands::cmd_review(&mut project, &paths, &only, all, cli.json)
        }
        Commands::Dependents { target } => {
            commands::cmd_dependents(&mut project, &target, cli.json)
        }
        Commands::Deviations { all, targets } => {
            commands::cmd_deviations(&project, &targets, all, cli.json)
        }
        Commands::Assertions { uncovered, paths } => {
            commands::cmd_assertions(&project, &paths, uncovered, cli.json)
        }
        Commands::Hash { target } => commands::cmd_hash(&mut project, &target, cli.json),
    }
}

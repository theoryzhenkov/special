use crate::error::CliError;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_FILENAME: &str = "special.conf.toml";
pub const SUPPORTED_VERSION: &str = "0.2";

#[derive(Debug, Clone)]
pub struct Config {
    pub project_root: PathBuf,
    pub version: String,
    pub root: String,
    pub paths: Vec<String>,
    pub naming_order: Vec<String>,
    pub tests: Option<Vec<String>>,
    pub ignore: Vec<String>,
    pub ignore_rules: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    version: Option<String>,
    root: Option<String>,
    paths: Option<Vec<String>>,
    naming_order: Option<Vec<String>>,
    tests: Option<Vec<String>>,
    ignore: Option<Vec<String>>,
    ignore_rules: Option<Vec<String>>,
}

impl Config {
    /// Discover `special.conf.toml` in `cwd` or its nearest ancestor; if none exists,
    /// treat `cwd` as project root with defaults (which sets `version = "0.1"` per spec).
    pub fn discover(cwd: &Path) -> Result<Self, CliError> {
        let mut dir = cwd.to_path_buf();
        let mut found: Option<PathBuf> = None;

        loop {
            let candidate = dir.join(CONFIG_FILENAME);
            if candidate.is_file() {
                found = Some(dir);
                break;
            }
            if !dir.pop() {
                break;
            }
        }

        let (project_root, raw) = match found {
            Some(root_dir) => {
                let conf_path = root_dir.join(CONFIG_FILENAME);
                let content = fs::read_to_string(&conf_path).map_err(|e| {
                    CliError::Io(format!("failed to read {}: {e}", conf_path.display()))
                })?;
                let parsed: RawConfig = toml::from_str(&content).map_err(|e| {
                    CliError::Config(format!("invalid {}: {e}", conf_path.display()))
                })?;
                (root_dir, parsed)
            }
            None => (
                cwd.to_path_buf(),
                RawConfig {
                    version: None,
                    root: None,
                    paths: None,
                    naming_order: None,
                    tests: None,
                    ignore: None,
                    ignore_rules: None,
                },
            ),
        };

        let version = raw.version.unwrap_or_else(|| "0.1".to_string());
        if version != SUPPORTED_VERSION {
            let hint = if version == "0.1" {
                " This CLI implements SPECial 0.2 only; see CHANGELOG.md (Migrating from 0.1) and set `version = \"0.2\"` in special.conf.toml."
            } else {
                " This CLI implements SPECial 0.2 only."
            };
            return Err(CliError::Config(format!(
                "unsupported SPECial version `{version}`.{hint}"
            )));
        }

        let root = normalize_spec_path(&raw.root.unwrap_or_else(|| "README".to_string()));
        let paths = raw.paths.unwrap_or_else(|| vec![".".to_string()]);
        let naming_order = raw.naming_order.unwrap_or_else(|| {
            vec![
                "lifecycle".to_string(),
                "type".to_string(),
                "scope".to_string(),
            ]
        });

        Ok(Config {
            project_root,
            version,
            root,
            paths,
            naming_order,
            tests: raw.tests,
            ignore: raw.ignore.unwrap_or_default(),
            ignore_rules: raw.ignore_rules.unwrap_or_default(),
        })
    }
}

/// Normalize a spec path: use forward slashes, strip leading `./` and trailing `.md`.
pub fn normalize_spec_path(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    while let Some(stripped) = s.strip_prefix("./") {
        s = stripped.to_string();
    }
    if let Some(stripped) = s.strip_suffix(".md") {
        s = stripped.to_string();
    }
    while s.ends_with('/') && s.len() > 1 {
        s.pop();
    }
    s
}

/// Normalize a generic project-relative path (keeps extension, strips leading `./`).
pub fn normalize_rel_path(raw: &str, project_root: &Path) -> String {
    let p = Path::new(raw.trim());
    let rel = if p.is_absolute() {
        p.strip_prefix(project_root).unwrap_or(p)
    } else {
        p
    };
    let mut s = rel.to_string_lossy().replace('\\', "/");
    while let Some(stripped) = s.strip_prefix("./") {
        s = stripped.to_string();
    }
    s
}

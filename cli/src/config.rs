use crate::error::CliError;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_FILENAME: &str = "special.conf.toml";
pub const SUPPORTED_VERSION: &str = "0.3";

// @special: docs/L1-profiles#profile-schema@fcb8d816e85f
#[derive(Debug, Clone, Default, Deserialize)]
pub struct FieldDef {
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub values: Option<Vec<String>>,
    #[serde(default)]
    pub prefix: bool,
    #[serde(default)]
    pub prefix_exempt: Vec<String>,
    #[serde(default)]
    pub budgets: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinkKindDef {
    #[serde(default)]
    pub seen: bool,
    #[serde(default = "default_true")]
    pub bundle: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize)]
struct ProfileFile {
    #[serde(default)]
    ephemeral: Option<Vec<String>>,
    #[serde(default)]
    code_field: Option<String>,
    #[serde(default)]
    fields: BTreeMap<String, FieldDef>,
    #[serde(default)]
    links: BTreeMap<String, LinkKindDef>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawConfig {
    version: Option<String>,
    #[serde(default)]
    profile: Option<String>,
    #[serde(default)]
    root: Option<String>,
    #[serde(default)]
    paths: Option<Vec<String>>,
    #[serde(default)]
    code_paths: Option<Vec<String>>,
    #[serde(default)]
    ephemeral: Option<Vec<String>>,
    #[serde(default)]
    code_field: Option<String>,
    #[serde(default)]
    ignore: Vec<String>,
    #[serde(default)]
    ignore_rules: Vec<String>,
    #[serde(default)]
    fields: BTreeMap<String, FieldDef>,
    #[serde(default)]
    links: BTreeMap<String, LinkKindDef>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub version: String,
    pub profile_name: String,
    pub root: Option<String>,
    pub paths: Vec<String>,
    pub code_paths: Option<Vec<String>>,
    pub ephemeral: Vec<String>,
    pub code_field: String,
    pub ignore: Vec<String>,
    pub ignore_rules: Vec<String>,
    pub fields: BTreeMap<String, FieldDef>,
    pub links: BTreeMap<String, LinkKindDef>,
}

impl Default for Config {
    fn default() -> Self {
        let base = builtin_profile("none").expect("none profile always exists");
        Self {
            version: SUPPORTED_VERSION.to_string(),
            profile_name: "none".to_string(),
            root: None,
            paths: vec![".".to_string()],
            code_paths: None,
            ephemeral: default_ephemeral(),
            code_field: "code".to_string(),
            ignore: Vec::new(),
            ignore_rules: Vec::new(),
            fields: base.fields,
            links: base.links,
        }
    }
}

fn default_ephemeral() -> Vec<String> {
    vec!["**/eph/**".to_string(), "**/EPH-*".to_string()]
}

// @special: docs/L1-profiles#builtins@39004f1f6d19
fn builtin_profile(name: &str) -> Option<ProfileFile> {
    match name {
        "none" => {
            let mut links = BTreeMap::new();
            links.insert(
                "depends".to_string(),
                LinkKindDef {
                    seen: true,
                    bundle: true,
                },
            );
            links.insert(
                "see".to_string(),
                LinkKindDef {
                    seen: false,
                    bundle: true,
                },
            );
            Some(ProfileFile {
                ephemeral: Some(default_ephemeral()),
                code_field: Some("code".to_string()),
                fields: BTreeMap::new(),
                links,
            })
        }
        "standard" => {
            let mut fields = BTreeMap::new();
            fields.insert(
                "summary".to_string(),
                FieldDef {
                    required: true,
                    ..FieldDef::default()
                },
            );
            let mut budgets = BTreeMap::new();
            budgets.insert("root".to_string(), 1000);
            budgets.insert("L0".to_string(), 2000);
            budgets.insert("L1".to_string(), 3000);
            budgets.insert("L2".to_string(), 4000);
            budgets.insert("L3".to_string(), 4000);
            fields.insert(
                "scope".to_string(),
                FieldDef {
                    required: true,
                    values: Some(
                        ["root", "L0", "L1", "L2", "L3"]
                            .into_iter()
                            .map(String::from)
                            .collect(),
                    ),
                    prefix: true,
                    prefix_exempt: vec!["root".to_string()],
                    budgets,
                },
            );
            let mut links = BTreeMap::new();
            links.insert(
                "depends".to_string(),
                LinkKindDef {
                    seen: true,
                    bundle: true,
                },
            );
            links.insert(
                "see".to_string(),
                LinkKindDef {
                    seen: false,
                    bundle: true,
                },
            );
            Some(ProfileFile {
                ephemeral: Some(default_ephemeral()),
                code_field: Some("code".to_string()),
                fields,
                links,
            })
        }
        _ => None,
    }
}

// @special: docs/L1-profiles#config@0186a4cddd13
/// Find the nearest ancestor containing `special.conf.toml`, or fall back to `start_dir`.
pub fn discover_project(start_dir: &Path) -> Result<(PathBuf, Config), CliError> {
    let abs = fs::canonicalize(start_dir).unwrap_or_else(|_| start_dir.to_path_buf());
    for ancestor in abs.ancestors() {
        let candidate = ancestor.join(CONFIG_FILENAME);
        if candidate.is_file() {
            let cfg = load_config_file(ancestor, &candidate)?;
            return Ok((ancestor.to_path_buf(), cfg));
        }
    }
    Ok((abs, Config::default()))
}

fn load_config_file(project_root: &Path, path: &Path) -> Result<Config, CliError> {
    let raw_str = fs::read_to_string(path)
        .map_err(|e| CliError::Io(format!("failed to read {}: {e}", path.display())))?;
    let raw: RawConfig = toml::from_str(&raw_str)
        .map_err(|e| CliError::Config(format!("invalid {}: {e}", path.display())))?;

    let version = raw.version.unwrap_or_else(|| "0.1".to_string());
    if version != SUPPORTED_VERSION {
        return Err(CliError::Config(format!(
            "unsupported SPECial version `{version}`. This CLI implements SPECial {SUPPORTED_VERSION}; update `version = \"{SUPPORTED_VERSION}\"` in {CONFIG_FILENAME}."
        )));
    }

    let profile_name = raw.profile.unwrap_or_else(|| "none".to_string());
    let base = if let Some(b) = builtin_profile(&profile_name) {
        b
    } else {
        let ppath = project_root.join(&profile_name);
        let pstr = fs::read_to_string(&ppath).map_err(|e| {
            CliError::Config(format!(
                "failed to load profile `{profile_name}` ({}): {e}",
                ppath.display()
            ))
        })?;
        toml::from_str(&pstr)
            .map_err(|e| CliError::Config(format!("invalid profile `{profile_name}`: {e}")))?
    };

    let mut fields = base.fields;
    for (k, v) in raw.fields {
        fields.insert(k, v);
    }

    let mut links = base.links;
    for (k, v) in raw.links {
        links.insert(k, v);
    }

    let ephemeral = raw
        .ephemeral
        .or(base.ephemeral)
        .unwrap_or_else(default_ephemeral);

    let code_field = raw
        .code_field
        .or(base.code_field)
        .unwrap_or_else(|| "code".to_string());

    let paths = raw
        .paths
        .unwrap_or_else(|| vec![".".to_string()])
        .into_iter()
        .map(|p| normalize_dir_path(&p))
        .collect();

    let code_paths = raw
        .code_paths
        .map(|v| v.into_iter().map(|p| normalize_dir_path(&p)).collect());

    let root = raw.root.map(|r| normalize_path(&r));

    Ok(Config {
        version,
        profile_name,
        root,
        paths,
        code_paths,
        ephemeral,
        code_field,
        ignore: raw.ignore,
        ignore_rules: raw.ignore_rules,
        fields,
        links,
    })
}

// @special: docs/L1-graph#addresses@9bcbac1078ea
/// Normalize a canonical node path: forward slashes, no leading `./`, strips `.md` suffix only.
pub fn normalize_path(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    while let Some(stripped) = s.strip_prefix("./") {
        s = stripped.to_string();
    }
    if let Some(stripped) = s.strip_suffix(".md") {
        s = stripped.to_string();
    }
    s.trim_end_matches('/').to_string()
}

/// Normalize a directory path in config (`"."` stays `"."`).
pub fn normalize_dir_path(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    while let Some(stripped) = s.strip_prefix("./") {
        s = stripped.to_string();
    }
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() {
        ".".to_string()
    } else {
        trimmed.to_string()
    }
}

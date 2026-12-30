use std::fmt;

// @special: docs/L1-cli#invocation@f1aad1ca989e
/// Exit codes per `docs/L1-cli#invocation`:
/// - 0: success
/// - 1: check found errors (or warnings under `--strict`), or a named target is missing
/// - 2: usage, configuration, version-gate, or I/O error
#[derive(Debug)]
pub enum CliError {
    /// Exit code 1: named target missing.
    MissingTarget(String),
    /// Exit code 2: invalid CLI arguments or usage.
    Usage(String),
    /// Exit code 2: configuration, profile, or version-gate error.
    Config(String),
    /// Exit code 2: filesystem or I/O error.
    Io(String),
}

impl CliError {
    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::MissingTarget(_) => 1,
            CliError::Usage(_) | CliError::Config(_) | CliError::Io(_) => 2,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::MissingTarget(msg)
            | CliError::Usage(msg)
            | CliError::Config(msg)
            | CliError::Io(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<std::io::Error> for CliError {
    fn from(err: std::io::Error) -> Self {
        CliError::Io(err.to_string())
    }
}

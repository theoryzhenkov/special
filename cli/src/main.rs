use std::env;
use std::io::{self, Write};
use std::process;

fn main() {
    let cwd = env::current_dir().unwrap_or_else(|e| {
        eprintln!("error: failed to determine current directory: {e}");
        process::exit(2);
    });
    let (stdout, stderr, code) = special_cli::run_from(env::args_os(), &cwd);
    if !stdout.is_empty() {
        let _ = io::stdout().write_all(stdout.as_bytes());
    }
    if !stderr.is_empty() {
        let _ = io::stderr().write_all(stderr.as_bytes());
    }
    process::exit(code);
}

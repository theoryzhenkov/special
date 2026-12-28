use std::env;
use std::io::{self, Write};
use std::process;

fn main() {
    let cwd = env::current_dir().unwrap_or_else(|e| {
        eprintln!("error: failed to determine cwd: {e}");
        process::exit(2);
    });
    let out = special_cli::run_from_args(env::args_os(), &cwd);
    if out.exit_code == 2 && !out.stdout.trim_start().starts_with('{') {
        let _ = io::stderr().write_all(out.stdout.as_bytes());
    } else {
        let _ = io::stdout().write_all(out.stdout.as_bytes());
    }
    process::exit(out.exit_code);
}

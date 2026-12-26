//! Command line entry points for the development pair workflow.
#![forbid(unsafe_code)]

mod check;
mod lsp;
mod report;

use std::io::{self, Write};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: rattle-tools check --pair [--workspace DIR] [--json]\n       rattle-tools lsp --pair";

// Rust's standard output stream deliberately ignores EBADF. A successful
// check must have delivered its report even when stdout was redirected.
#[cfg(unix)]
fn output() -> io::Result<std::fs::File> {
    use std::os::fd::AsFd;
    Ok(io::stdout().as_fd().try_clone_to_owned()?.into())
}

#[cfg(not(unix))]
fn output() -> io::Result<io::Stdout> {
    Ok(io::stdout())
}

fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("check") => check::run(args),
        Some("lsp") if args.eq([std::ffi::OsStr::new("--pair")]) => Ok(lsp::run()?),
        Some("lsp") => Err(format!("The server requires exactly lsp --pair.\n{USAGE}").into()),
        _ => Err(format!("Unsupported command.\n{USAGE}").into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "rattle-tools: {error}");
            ExitCode::from(2)
        }
    }
}

//! Command line entry points for the development pair workflow.
#![forbid(unsafe_code)]

mod check;
mod report;

use std::io::{self, Write};
use std::process::ExitCode;

const USAGE: &str = "Usage: rattle-tools check --pair [--workspace DIR] [--json]";

fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("check") => check::run(args),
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

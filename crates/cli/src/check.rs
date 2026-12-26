use crate::USAGE;
use crate::report::{Report, exit_status};
use rattle_tools_host::{Limits, PairRoot, analyze};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

struct Options {
    workspace: PathBuf,
    json: bool,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, &'static str> {
        let mut workspace = None;
        let mut pair = false;
        let mut json = false;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--pair") if !pair => pair = true,
                Some("--json") if !json => json = true,
                Some("--workspace") if workspace.is_none() => {
                    let message = "--workspace requires a directory.";
                    let path = args.next().ok_or(message)?;
                    if path.is_empty() || path.as_encoded_bytes().starts_with(b"-") {
                        return Err(message);
                    }
                    workspace = Some(PathBuf::from(path));
                }
                _ => return Err("Unsupported or duplicate option."),
            }
        }
        if !pair {
            return Err("This preview requires --pair.");
        }
        Ok(Self {
            workspace: workspace.unwrap_or_else(|| PathBuf::from(".")),
            json,
        })
    }
}

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> Result<u8, Box<dyn std::error::Error>> {
    let options = Options::parse(args).map_err(|error| format!("{error}\n{USAGE}"))?;
    let root = PairRoot::open(&options.workspace)?;
    let pair = root.read();
    let report = Report::from_analysis(&analyze(&pair, Limits::default()));
    write_report(&report, options.json)
        .map_err(|error| format!("Could not write the pair report ({error})"))?;
    Ok(exit_status(&report))
}

fn write_report(report: &Report, json: bool) -> io::Result<()> {
    let mut out = io::BufWriter::new(crate::output()?);
    if json {
        serde_json::to_writer_pretty(&mut out, report)?;
        writeln!(out)?;
    } else {
        report.write_text(&mut out)?;
    }
    out.flush()
}

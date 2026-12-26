//! Schema 1 describes the two selected paths, including unavailable inputs.
//! A pass may find errors and still have complete coverage.
use rattle_tools_host::{Analysis, FileId, PairFile, Pass, PassStatus, Severity, Unavailable};
use serde::{Serialize, Serializer};
use std::io::{self, Write};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    schema_version: u32,
    scope: &'static str,
    checks: &'static str,
    excluded_capabilities: &'static [&'static str],
    offset_encoding: &'static str,
    inputs: Inputs,
    coverage: Coverage,
    diagnostics: Vec<Finding>,
}

#[derive(Serialize)]
struct Inputs {
    discovered: usize,
    eligible: usize,
    examined: usize,
    excluded: usize,
    blocked: usize,
}

#[derive(Serialize)]
struct Coverage {
    complete: bool,
    passes: Vec<PassReport>,
}

#[derive(Serialize)]
struct PassReport {
    path: &'static str,
    pass: &'static str,
    #[serde(serialize_with = "serialize_status")]
    status: PassStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    path: &'static str,
    start: u32,
    end: u32,
    code: &'static str,
    severity: &'static str,
    message: &'static str,
    origin: &'static str,
    related_targets: [(); 0],
    edits: [(); 0],
}

fn path(file: FileId) -> &'static str {
    if file == PairFile::Caller.id() {
        PairFile::Caller.path()
    } else {
        assert_eq!(file, PairFile::Provider.id());
        PairFile::Provider.path()
    }
}

fn pass_name(pass: Pass) -> &'static str {
    match pass {
        Pass::Input => "input",
        Pass::Syntax => "syntax",
        Pass::Bodies => "bodies",
        Pass::Exports => "exports",
        Pass::References => "references",
    }
}

fn status_name(status: PassStatus) -> &'static str {
    match status {
        PassStatus::Complete => "complete",
        PassStatus::InvalidSource => "invalidSource",
        PassStatus::Unsupported => "unsupported",
        PassStatus::Limited => "limited",
        PassStatus::Unavailable(_) => "unavailable",
    }
}

fn serialize_status<S: Serializer>(status: &PassStatus, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(status_name(*status))
}

fn reason_name(reason: Unavailable) -> &'static str {
    match reason {
        Unavailable::Missing => "missing",
        Unavailable::Denied => "denied",
        Unavailable::OutsideRoot => "outsideRoot",
        Unavailable::NotRegular => "notRegular",
        Unavailable::Aliased => "aliased",
        Unavailable::InvalidUtf8 => "invalidUtf8",
        Unavailable::TooLarge => "tooLarge",
        Unavailable::Io => "io",
    }
}

impl Report {
    pub(crate) fn from_analysis(result: &Analysis) -> Self {
        // The pair binding supplies two known, eligible paths without a scan.
        // A syntax error affects its pass, not the file availability count.
        let files = [result.input().caller(), result.input().provider()];
        let examined = files.iter().filter(|input| input.text().is_ok()).count();
        let passes = result
            .coverage()
            .passes()
            .iter()
            .map(|p| PassReport {
                path: path(p.file),
                pass: pass_name(p.pass),
                status: p.status,
                reason: match p.status {
                    PassStatus::Unavailable(reason) => Some(reason_name(reason)),
                    _ => None,
                },
            })
            .collect();

        let mut diagnostics: Vec<_> = result
            .diagnostics()
            .iter()
            .map(|issue| {
                let d = &issue.diagnostic;
                Finding {
                    path: path(issue.file),
                    start: d.span.start(),
                    end: d.span.end(),
                    code: d.code,
                    severity: match d.severity {
                        Severity::Error => "error",
                    },
                    message: d.message,
                    origin: pass_name(issue.origin),
                    related_targets: [],
                    edits: [],
                }
            })
            .collect();
        diagnostics.sort_by_key(|d| (d.path, d.start, d.end, d.code));

        Self {
            schema_version: 1,
            scope: "pair",
            checks: "Structure and qualified local specification members",
            excluded_capabilities: &[
                "project discovery",
                "type checking",
                "proof verification",
                "lint",
                "formatting",
                "edits",
            ],
            offset_encoding: "utf-8-bytes",
            inputs: Inputs {
                discovered: files.len(),
                eligible: files.len(),
                examined,
                excluded: 0,
                blocked: files.len() - examined,
            },
            coverage: Coverage {
                complete: result.coverage().is_complete(),
                passes,
            },
            diagnostics,
        }
    }

    pub(crate) fn write_text(&self, out: &mut impl Write) -> io::Result<()> {
        writeln!(out, "Rattle Tools {} check — {}", self.scope, self.checks)?;
        writeln!(
            out,
            "Outside this check — {}",
            self.excluded_capabilities.join(", ")
        )?;
        let n = &self.inputs;
        writeln!(
            out,
            "Inputs — {} discovered, {} eligible, {} examined, {} excluded, {} blocked",
            n.discovered, n.eligible, n.examined, n.excluded, n.blocked
        )?;
        for p in &self.coverage.passes {
            write!(out, "  {} {} — {}", p.path, p.pass, status_name(p.status))?;
            if let Some(reason) = p.reason {
                write!(out, " ({reason})")?;
            }
            writeln!(out)?;
        }
        let count = self.diagnostics.len();
        let noun = if count == 1 {
            "diagnostic"
        } else {
            "diagnostics"
        };
        writeln!(out, "{count} {noun} (half-open UTF-8 byte ranges)")?;
        for d in &self.diagnostics {
            writeln!(
                out,
                "{} [{},{}) {} {} ({}) — {}",
                d.path, d.start, d.end, d.severity, d.code, d.origin, d.message
            )?;
        }
        Ok(())
    }
}

/// Incomplete work takes priority over ordinary findings. A syntax error
/// that blocks a dependent pass is itself a finding and still returns 1.
pub(crate) fn exit_status(report: &Report) -> u8 {
    if report.coverage.passes.iter().any(|p| {
        matches!(
            p.status,
            PassStatus::Unsupported | PassStatus::Limited | PassStatus::Unavailable(_)
        )
    }) {
        2
    } else if !report.diagnostics.is_empty() {
        1
    } else if report.coverage.complete {
        0
    } else {
        2
    }
}

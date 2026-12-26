//! Analysis of one selected caller and its specification provider.
//! File identity, input availability and coverage travel with each build.

use crate::query::Queries;
use crate::{
    Diagnostic, DiagnosticCause as Cause, FileId, Limits, Span, TargetId, Unavailable,
    check_bodies, collect_sites, index_spec, parse_rattle,
};
use std::{fmt, sync::Arc};

/// An immutable input. Unreadable and empty files have different meanings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileInput {
    id: FileId,
    content: Result<Arc<str>, Unavailable>,
}

impl FileInput {
    pub fn available(id: FileId, text: impl Into<Arc<str>>) -> Self {
        Self {
            id,
            content: Ok(text.into()),
        }
    }

    pub fn unavailable(id: FileId, reason: Unavailable) -> Self {
        Self {
            id,
            content: Err(reason),
        }
    }

    pub fn id(&self) -> FileId {
        self.id
    }

    pub fn text(&self) -> Result<&str, Unavailable> {
        self.content.as_deref().map_err(|&reason| reason)
    }
}

/// The two roles cannot share a file ID, even if a file is unavailable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DuplicateFileId(pub FileId);

impl fmt::Display for DuplicateFileId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let FileId(id) = self.0;
        write!(out, "caller and provider share file ID {id}")
    }
}

impl std::error::Error for DuplicateFileId {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PairInput {
    target: TargetId,
    caller: FileInput,
    provider: FileInput,
}

impl PairInput {
    pub fn new(
        target: TargetId,
        caller: FileInput,
        provider: FileInput,
    ) -> Result<Self, DuplicateFileId> {
        if caller.id == provider.id {
            return Err(DuplicateFileId(caller.id));
        }
        Ok(Self {
            target,
            caller,
            provider,
        })
    }

    pub fn target(&self) -> TargetId {
        self.target
    }

    pub fn caller(&self) -> &FileInput {
        &self.caller
    }

    pub fn provider(&self) -> &FileInput {
        &self.provider
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pass {
    Input,
    Syntax,
    Bodies,
    Exports,
    References,
}

/// Whether this pass could examine everything in its supported scope.
/// A completed pass can still find errors, such as a proven missing member.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PassStatus {
    Complete,
    InvalidSource,
    Unsupported,
    Limited,
    Unavailable(Unavailable),
}

impl PassStatus {
    fn from_diagnostics(issues: &[Diagnostic]) -> Self {
        let mut status = Self::Complete;
        for issue in issues {
            match issue.cause {
                Cause::TokenLimit | Cause::NestingLimit | Cause::SourceTooLarge => {
                    return Self::Limited;
                }
                Cause::UnsupportedExport | Cause::BodySourceMismatch => status = Self::Unsupported,
                _ if status == Self::Complete => status = Self::InvalidSource,
                _ => {}
            }
        }
        status
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PassCoverage {
    pub file: FileId,
    pub pass: Pass,
    pub status: PassStatus,
}

/// Both inputs, caller syntax and bodies, provider exports and caller references.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Coverage([PassCoverage; 6]);

impl Coverage {
    pub fn passes(&self) -> &[PassCoverage] {
        &self.0
    }

    pub fn is_complete(&self) -> bool {
        self.0.iter().all(|p| p.status == PassStatus::Complete)
    }

    pub fn unavailable(&self, file: FileId) -> Option<Unavailable> {
        self.0.iter().find_map(|p| match p.status {
            PassStatus::Unavailable(reason) if p.pass == Pass::Input && p.file == file => {
                Some(reason)
            }
            _ => None,
        })
    }
}

/// Input failures use an empty span at byte zero of the unavailable file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileDiagnostic {
    pub file: FileId,
    pub origin: Pass,
    pub diagnostic: Diagnostic,
}

/// The immutable pair and the results of one analysis. Query positions and
/// returned locations always refer to this build's input text.
pub struct Analysis {
    input: PairInput,
    coverage: Coverage,
    diagnostics: Vec<FileDiagnostic>,
    pub(crate) queries: Queries,
}

impl Analysis {
    pub fn input(&self) -> &PairInput {
        &self.input
    }

    pub fn coverage(&self) -> &Coverage {
        &self.coverage
    }

    pub fn diagnostics(&self) -> &[FileDiagnostic] {
        &self.diagnostics
    }
}

fn availability(file: &FileInput, diagnostics: &mut Vec<FileDiagnostic>) -> PassStatus {
    let Err(reason) = file.text() else {
        return PassStatus::Complete;
    };
    diagnostics.push(FileDiagnostic {
        file: file.id,
        origin: Pass::Input,
        diagnostic: Cause::Unavailable(reason).at(Span::checked("", 0, 0).unwrap()),
    });
    PassStatus::Unavailable(reason)
}

/// Rebuild the pair from immutable text. The same limits apply independently
/// to the two sources. This operation never reads disk or follows an import.
pub fn analyze(input: &PairInput, limits: Limits) -> Analysis {
    let caller = &input.caller;
    let provider = &input.provider;
    let mut diagnostics = Vec::new();
    let caller_input = availability(caller, &mut diagnostics);
    let provider_input = availability(provider, &mut diagnostics);

    let mut record = |file, origin, findings: &[Diagnostic]| {
        diagnostics.extend(findings.iter().cloned().map(|diagnostic| FileDiagnostic {
            file,
            origin,
            diagnostic,
        }));
        PassStatus::from_diagnostics(findings)
    };
    let (mut queries, exports) = if let Ok(text) = provider.text() {
        let index = index_spec(text, limits);
        let status = record(provider.id, Pass::Exports, index.diagnostics());
        (Queries::from_headers(text, &index), status)
    } else {
        (Queries::default(), provider_input)
    };

    let (syntax, bodies) = if let Ok(text) = caller.text() {
        let file = parse_rattle(text, limits);
        let syntax = record(caller.id, Pass::Syntax, file.diagnostics());
        let local = check_bodies(text, &file, limits);
        let bodies = record(caller.id, Pass::Bodies, &local);
        let sites = collect_sites(text, &file);
        queries.link(input, sites, &mut diagnostics);
        (
            syntax,
            if syntax == PassStatus::Complete {
                bodies
            } else {
                syntax
            },
        )
    } else {
        (caller_input, caller_input)
    };

    let references = if syntax == PassStatus::Complete {
        exports
    } else {
        syntax
    };
    let pass = |file, pass, status| PassCoverage { file, pass, status };
    let coverage = Coverage([
        pass(caller.id, Pass::Input, caller_input),
        pass(provider.id, Pass::Input, provider_input),
        pass(caller.id, Pass::Syntax, syntax),
        pass(caller.id, Pass::Bodies, bodies),
        pass(provider.id, Pass::Exports, exports),
        pass(caller.id, Pass::References, references),
    ]);
    Analysis {
        input: input.clone(),
        coverage,
        diagnostics,
        queries,
    }
}
